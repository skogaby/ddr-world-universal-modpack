//! The WebSocket to bemani-buddy, on a thread of its own.
//!
//! The socket doesn't block: the thread looks at it every millisecond during a
//! match, and less often otherwise. TLS is rustls with its own root certificates,
//! as in the updater, so that Windows 7 can use it too.

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::pki_types::ServerName;
use tungstenite::handshake::HandshakeError;
use tungstenite::http::Uri;
use tungstenite::{Error, Message, WebSocket};

use super::client::Outgoing;
use super::protocol::{Frame, ServerMessage};
use super::with;
use crate::{log_info, log_warn};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// The server pings every 5 s.
const SILENCE_LIMIT: Duration = Duration::from_secs(15);
const FIRST_DELAY: Duration = Duration::from_secs(1);
const LAST_DELAY: Duration = Duration::from_secs(60);
/// A server without the route may get it with an update.
const NO_ROUTE_DELAY: Duration = Duration::from_secs(600);

/// Keep a link to `url` for the rest of the process's life.
pub fn start(url: String) {
    let spawned = std::thread::Builder::new()
        .name("battle-link".into())
        .spawn(move || run(&url));
    if let Err(e) = spawned {
        log_warn!("BattleNet: no link thread: {}", e);
    }
}

fn run(url: &str) {
    let mut delay = FIRST_DELAY;
    let mut last_failure = String::new();
    loop {
        let wait = match connect(url) {
            Ok(socket) => {
                last_failure.clear();
                let since = Instant::now();
                with(|c| c.connected());
                let end = serve(socket);
                with(|c| c.disconnected(Instant::now()));
                log_info!("BattleNet: link closed: {}", end);
                if since.elapsed() > LAST_DELAY {
                    delay = FIRST_DELAY;
                }
                delay
            }
            Err(Failure::NoRoute) => {
                report(&mut last_failure, "the server has no battle service");
                NO_ROUTE_DELAY
            }
            Err(Failure::Other(reason)) => {
                report(&mut last_failure, &reason);
                delay
            }
        };
        delay = (delay * 2).min(LAST_DELAY);
        let until = Instant::now() + wait;
        let soon = Instant::now() + FIRST_DELAY;
        while Instant::now() < until {
            let urgent = with(|c| c.is_urgent()).unwrap_or(false);
            if urgent && Instant::now() >= soon {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Log a failure, but not the same one again and again.
fn report(last: &mut String, reason: &str) {
    if last != reason {
        log_warn!("BattleNet: no link: {}", reason);
        *last = reason.to_owned();
    }
}

enum Failure {
    NoRoute,
    Other(String),
}

impl<E: std::fmt::Display> From<E> for Failure {
    fn from(e: E) -> Self {
        Failure::Other(e.to_string())
    }
}

enum Stream {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

impl Stream {
    fn tcp(&self) -> &TcpStream {
        match self {
            Stream::Plain(tcp) => tcp,
            Stream::Tls(tls) => &tls.sock,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(tcp) => tcp.read(buffer),
            Stream::Tls(tls) => tls.read(buffer),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(tcp) => tcp.write(data),
            Stream::Tls(tls) => tls.write(data),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::Plain(tcp) => tcp.flush(),
            Stream::Tls(tls) => tls.flush(),
        }
    }
}

// `ring` has no post-quantum key exchange; the alternative doesn't run on
// Windows 7.
#[allow(deprecated)]
fn connect(url: &str) -> Result<WebSocket<Stream>, Failure> {
    let uri: Uri = url.parse()?;
    let host = uri.host().ok_or("the URL has no host")?;
    let secure = uri.scheme_str() == Some("wss");
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });

    let bare_host = host.trim_matches(['[', ']']);
    let mut tcp = Err(io::Error::from(io::ErrorKind::NotFound));
    for address in (bare_host, port).to_socket_addrs()? {
        tcp = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT);
        if tcp.is_ok() {
            break;
        }
    }
    let tcp = tcp?;
    tcp.set_nodelay(true)?;
    tcp.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    tcp.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;

    let stream = if secure {
        let roots = rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = ServerName::try_from(bare_host.to_owned())?;
        let tls = rustls::ClientConnection::new(Arc::new(config), name)?;
        Stream::Tls(Box::new(rustls::StreamOwned::new(tls, tcp)))
    } else {
        Stream::Plain(tcp)
    };

    match tungstenite::client(url, stream) {
        Ok((socket, _)) => {
            socket.get_ref().tcp().set_nonblocking(true)?;
            Ok(socket)
        }
        Err(HandshakeError::Failure(Error::Http(response))) if response.status() == 404 => {
            Err(Failure::NoRoute)
        }
        Err(HandshakeError::Failure(e)) => Err(e.into()),
        Err(HandshakeError::Interrupted(_)) => Err(Failure::Other("the server is silent".into())),
    }
}

/// Carry messages until the link ends; says why it did.
fn serve(mut socket: WebSocket<Stream>) -> String {
    let mut heard = Instant::now();
    // The network takes no more: leave the rest with the client, which drops
    // what gets too old.
    let mut full = false;
    loop {
        loop {
            match socket.read() {
                Ok(message) => {
                    heard = Instant::now();
                    match message {
                        Message::Text(text) => match serde_json::from_str(&text) {
                            Ok(message) => received(message),
                            Err(e) => log_warn!("BattleNet: unreadable message: {}", e),
                        },
                        Message::Binary(data) => {
                            if let Some(frame) = Frame::decode(&data) {
                                with(|c| c.received_frame(frame));
                            }
                        }
                        _ => {}
                    }
                }
                Err(e) if would_block(&e) => break,
                Err(e) => return e.to_string(),
            }
        }
        if heard.elapsed() > SILENCE_LIMIT {
            return "the server is silent".into();
        }

        while !full {
            let Some(outgoing) = with(|c| c.outgoing(Instant::now())).flatten() else {
                break;
            };
            let message = match outgoing {
                Outgoing::Text(text) => Message::text(text),
                Outgoing::Binary(data) => Message::binary(data),
            };
            match socket.write(message) {
                Ok(()) => {}
                Err(e) if would_block(&e) => full = true,
                Err(e) => return e.to_string(),
            }
        }
        match socket.flush() {
            Ok(()) => full = false,
            Err(e) if would_block(&e) => full = true,
            Err(e) => return e.to_string(),
        }

        let pause = with(|c| {
            if c.is_matched() {
                1
            } else if c.is_searching() {
                5
            } else {
                20
            }
        });
        std::thread::sleep(Duration::from_millis(pause.unwrap_or(20)));
    }
}

fn received(message: ServerMessage) {
    with(|c| c.received(message, Instant::now()));
}

fn would_block(e: &Error) -> bool {
    matches!(e, Error::Io(e) if e.kind() == io::ErrorKind::WouldBlock)
}
