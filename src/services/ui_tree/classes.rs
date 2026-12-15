//! The UI class table (design §4.2 `classes.rs`): the game classes
//! touch controls recognises by PRIMARY vtable, with the signature-store
//! names `SignatureStore::derive_ui_tree` resolves them under
//! (`core::signatures::UI_CLASS_VTABLES` — `ui_tree::init` checks the two
//! lists agree).
//!
//! Pure and `crate::`-free (`scripts/validate_touch_controls.sh`).

/// A recognised class. `Unknown` = a Component whose vtable is not in the
/// table (identified by its shared `update` slot instead).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiClass {
    Component,
    BaseButton,
    Button,
    GridPanel,
    InputEventDispatcher,
    View,
    SidePanel,
    MusicPanel,
    MusicCard,
    BlankCard,
    SpaceCard,
    EmptyContentCard,
    FolderHeaderCard,
    FilterCard,
    SortCard,
    FunctionMenuCard,
    FunctionCard,
    FolderPanel,
    FolderCard,
    FolderFrame,
    DifficultyPanel,
    MusicInfoPanel,
    VirtualButton,
    VirtualSelectBox,
    OptionPanel,
    FilterPanel,
    SortPanel,
    StageSkipPanel,
    TenkeyPanel,
    ScrollBar,
    StylePanel,
    TabHeader,
    TabComponent,
    /// `result::GraphTab` (a TabComponent).
    GraphTab,
    /// `result::WindowActor` (an actor, not a Component).
    ResultWindowActor,
    SelectMusicSequence,
    SelectStyleSequence,
    ResultSequence,
    TotalResultSequence,
    OptionForm,
    OptionTab,
    FilterCategoryButton,
    FilterButton,
    BreakTimeSequence,
    /// `entry::PreEntrySequence` (language select's sequence).
    PreEntrySequence,
    /// `entry::LanguageWindowActor` (an actor, not a Component).
    LanguageWindowActor,
    /// `entry::PaymentWindowActor` (one per side, mode select; an actor).
    PaymentWindowActor,
    /// `entry::EAmEntryRootSequence` (e-amusement entry's sequence).
    EAmEntryRootSequence,
    /// `entry::EAmEntryWindowActor` (one per side; an actor).
    EAmEntryWindowActor,
    /// The Galaxy Brave folder's wheel card (its trial opens in place).
    GalaxyBraveCard,
    /// One trial icon (a child of the card's icon GridPanel).
    GalaxyBraveIcon,
    /// The dan (Grade) folder's one wheel item holding the course list
    /// (absent on 20250805 / 20260224, as are the two below).
    GradePanel,
    GradeCard,
    /// The dan entrance (replaces the DifficultyPanel in the Grade folder).
    GradePreparePanel,
    Unknown,
}

/// What a class is, for the walk and the diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Selectable wheel / folder items.
    Card,
    /// Panels, containers and scroll bars (logical rects that can span the
    /// screen).
    Panel,
    /// Buttons, tabs, mode panels.
    Button,
    /// Invisible navigation nodes (logical rects, never outlined).
    Virtual,
    /// Other Components.
    Other,
    /// Not a Component (sequences, actors).
    NotComponent,
}

/// Every resolvable class with its store name (the table order is the
/// resolution order).
pub const CLASSES: &[(UiClass, &str)] = &[
    (UiClass::Component, "ui_vt_component"),
    (UiClass::BaseButton, "ui_vt_base_button"),
    (UiClass::Button, "ui_vt_button"),
    (UiClass::GridPanel, "ui_vt_grid_panel"),
    (
        UiClass::InputEventDispatcher,
        "ui_vt_input_event_dispatcher",
    ),
    (UiClass::View, "ui_vt_view"),
    (UiClass::SidePanel, "ui_vt_side_panel"),
    (UiClass::MusicPanel, "ui_vt_music_panel"),
    (UiClass::MusicCard, "ui_vt_music_card"),
    (UiClass::BlankCard, "ui_vt_blank_card"),
    (UiClass::SpaceCard, "ui_vt_space_card"),
    (UiClass::EmptyContentCard, "ui_vt_empty_content_card"),
    (UiClass::FolderHeaderCard, "ui_vt_folder_header_card"),
    (UiClass::FilterCard, "ui_vt_filter_card"),
    (UiClass::SortCard, "ui_vt_sort_card"),
    (UiClass::FunctionMenuCard, "ui_vt_function_menu_card"),
    (UiClass::FunctionCard, "ui_vt_function_card"),
    (UiClass::FolderPanel, "ui_vt_folder_panel"),
    (UiClass::FolderCard, "ui_vt_folder_card"),
    (UiClass::FolderFrame, "ui_vt_folder_frame"),
    (UiClass::DifficultyPanel, "ui_vt_difficulty_panel"),
    (UiClass::MusicInfoPanel, "ui_vt_music_info_panel"),
    (UiClass::VirtualButton, "ui_vt_virtual_button"),
    (UiClass::VirtualSelectBox, "ui_vt_virtual_select_box"),
    (UiClass::OptionPanel, "ui_vt_option_panel"),
    (UiClass::FilterPanel, "ui_vt_filter_panel"),
    (UiClass::SortPanel, "ui_vt_sort_panel"),
    (UiClass::StageSkipPanel, "ui_vt_stage_skip_panel"),
    (UiClass::TenkeyPanel, "ui_vt_tenkey_panel"),
    (UiClass::ScrollBar, "ui_vt_scroll_bar"),
    (UiClass::StylePanel, "ui_vt_style_panel"),
    (UiClass::TabHeader, "ui_vt_tab_header"),
    (UiClass::TabComponent, "ui_vt_tab_component"),
    (UiClass::GraphTab, "ui_vt_graph_tab"),
    (UiClass::ResultWindowActor, "ui_vt_result_window_actor"),
    (UiClass::SelectMusicSequence, "ui_vt_select_music_sequence"),
    (UiClass::SelectStyleSequence, "ui_vt_select_style_sequence"),
    (UiClass::ResultSequence, "ui_vt_result_sequence"),
    (UiClass::TotalResultSequence, "ui_vt_total_result_sequence"),
    (UiClass::OptionForm, "ui_vt_option_form"),
    (UiClass::OptionTab, "ui_vt_option_tab"),
    (
        UiClass::FilterCategoryButton,
        "ui_vt_filter_category_button",
    ),
    (UiClass::FilterButton, "ui_vt_filter_button"),
    (UiClass::BreakTimeSequence, "ui_vt_break_time_sequence"),
    (UiClass::PreEntrySequence, "ui_vt_pre_entry_sequence"),
    (UiClass::LanguageWindowActor, "ui_vt_language_window_actor"),
    (UiClass::PaymentWindowActor, "ui_vt_payment_window_actor"),
    (
        UiClass::EAmEntryRootSequence,
        "ui_vt_eam_entry_root_sequence",
    ),
    (UiClass::EAmEntryWindowActor, "ui_vt_eam_entry_window_actor"),
    (UiClass::GalaxyBraveCard, "ui_vt_galaxy_brave_card"),
    (UiClass::GalaxyBraveIcon, "ui_vt_galaxy_brave_icon"),
    (UiClass::GradePanel, "ui_vt_grade_panel"),
    (UiClass::GradeCard, "ui_vt_grade_card"),
    (UiClass::GradePreparePanel, "ui_vt_grade_prepare_panel"),
];

impl UiClass {
    /// Short name for logs.
    pub fn name(self) -> &'static str {
        match self {
            UiClass::Component => "Component",
            UiClass::BaseButton => "BaseButton",
            UiClass::Button => "Button",
            UiClass::GridPanel => "GridPanel",
            UiClass::InputEventDispatcher => "InputEventDispatcher",
            UiClass::View => "View",
            UiClass::SidePanel => "SidePanel",
            UiClass::MusicPanel => "MusicPanel",
            UiClass::MusicCard => "MusicCard",
            UiClass::BlankCard => "BlankCard",
            UiClass::SpaceCard => "SpaceCard",
            UiClass::EmptyContentCard => "EmptyContentCard",
            UiClass::FolderHeaderCard => "FolderHeaderCard",
            UiClass::FilterCard => "FilterCard",
            UiClass::SortCard => "SortCard",
            UiClass::FunctionMenuCard => "FunctionMenuCard",
            UiClass::FunctionCard => "FunctionCard",
            UiClass::FolderPanel => "FolderPanel",
            UiClass::FolderCard => "FolderCard",
            UiClass::FolderFrame => "FolderFrame",
            UiClass::DifficultyPanel => "DifficultyPanel",
            UiClass::MusicInfoPanel => "MusicInfoPanel",
            UiClass::VirtualButton => "VirtualButton",
            UiClass::VirtualSelectBox => "VirtualSelectBox",
            UiClass::OptionPanel => "OptionPanel",
            UiClass::FilterPanel => "FilterPanel",
            UiClass::SortPanel => "SortPanel",
            UiClass::StageSkipPanel => "StageSkipPanel",
            UiClass::TenkeyPanel => "TenkeyPanel",
            UiClass::ScrollBar => "ScrollBar",
            UiClass::StylePanel => "StylePanel",
            UiClass::TabHeader => "TabHeader",
            UiClass::TabComponent => "TabComponent",
            UiClass::GraphTab => "GraphTab",
            UiClass::ResultWindowActor => "result::WindowActor",
            UiClass::SelectMusicSequence => "SelectMusicSequence",
            UiClass::SelectStyleSequence => "SelectStyleSequence",
            UiClass::ResultSequence => "ResultSequence",
            UiClass::TotalResultSequence => "TotalResultSequence",
            UiClass::OptionForm => "OptionForm",
            UiClass::OptionTab => "OptionTab",
            UiClass::FilterCategoryButton => "FilterCategoryButton",
            UiClass::FilterButton => "FilterButton",
            UiClass::BreakTimeSequence => "BreakTimeSequence",
            UiClass::PreEntrySequence => "PreEntrySequence",
            UiClass::LanguageWindowActor => "LanguageWindowActor",
            UiClass::PaymentWindowActor => "PaymentWindowActor",
            UiClass::EAmEntryRootSequence => "EAmEntryRootSequence",
            UiClass::EAmEntryWindowActor => "EAmEntryWindowActor",
            UiClass::GalaxyBraveCard => "GalaxyBraveCard",
            UiClass::GalaxyBraveIcon => "GalaxyBraveIcon",
            UiClass::GradePanel => "GradePanel",
            UiClass::GradeCard => "GradeCard",
            UiClass::GradePreparePanel => "GradePreparePanel",
            UiClass::Unknown => "?",
        }
    }

    pub fn family(self) -> Family {
        use UiClass::*;
        match self {
            MusicCard | BlankCard | SpaceCard | EmptyContentCard | FolderHeaderCard
            | FilterCard | SortCard | FunctionMenuCard | FunctionCard | FolderCard
            | GalaxyBraveCard | GalaxyBraveIcon | GradeCard => Family::Card,
            View | SidePanel | MusicPanel | GridPanel | FolderPanel | FolderFrame
            | DifficultyPanel | MusicInfoPanel | OptionPanel | FilterPanel | SortPanel
            | StageSkipPanel | TenkeyPanel | TabComponent | GraphTab | ScrollBar | OptionForm
            | GradePanel | GradePreparePanel => Family::Panel,
            BaseButton | Button | StylePanel | TabHeader | OptionTab | FilterCategoryButton
            | FilterButton => Family::Button,
            VirtualButton | VirtualSelectBox | InputEventDispatcher => Family::Virtual,
            Component | Unknown => Family::Other,
            ResultWindowActor | SelectMusicSequence | SelectStyleSequence | ResultSequence
            | TotalResultSequence | BreakTimeSequence | PreEntrySequence | LanguageWindowActor
            | PaymentWindowActor | EAmEntryRootSequence | EAmEntryWindowActor => {
                Family::NotComponent
            }
        }
    }

    pub fn is_component(self) -> bool {
        self.family() != Family::NotComponent
    }

    /// Whether the rect is a drawn target worth outlining / reporting
    /// (virtual nodes carry logical layout rects; full-screen containers
    /// would frame the whole canvas).
    pub fn is_hit_target(self) -> bool {
        matches!(self.family(), Family::Card | Family::Button)
    }

    /// The selectable items of the song-select wheel (design §4.3).
    pub fn is_wheel_item(self) -> bool {
        use UiClass::*;
        matches!(
            self,
            MusicCard
                | FolderHeaderCard
                | FilterCard
                | SortCard
                | FunctionMenuCard
                | FunctionCard
                | EmptyContentCard
                | GalaxyBraveCard
        )
    }
}

/// The store name of `class` (`None` for `Unknown`).
pub fn store_name(class: UiClass) -> Option<&'static str> {
    CLASSES.iter().find(|(c, _)| *c == class).map(|(_, n)| *n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_complete_and_unique() {
        for (i, (c, n)) in CLASSES.iter().enumerate() {
            assert!(n.starts_with("ui_vt_"), "{n}");
            assert_ne!(*c, UiClass::Unknown);
            for (c2, n2) in &CLASSES[i + 1..] {
                assert_ne!(c, c2);
                assert_ne!(n, n2);
            }
            assert_eq!(store_name(*c), Some(*n));
            assert_ne!(c.name(), "?");
        }
        assert_eq!(store_name(UiClass::Unknown), None);
    }

    #[test]
    fn families() {
        assert!(UiClass::MusicCard.is_hit_target());
        assert!(UiClass::StylePanel.is_hit_target());
        assert!(!UiClass::VirtualButton.is_hit_target());
        assert!(!UiClass::View.is_hit_target());
        assert!(!UiClass::SelectMusicSequence.is_component());
        assert!(!UiClass::ResultWindowActor.is_component());
        assert!(UiClass::Unknown.is_component());
        assert!(UiClass::FunctionCard.is_wheel_item());
        assert!(!UiClass::FolderCard.is_wheel_item());
        assert!(!UiClass::BlankCard.is_wheel_item());
        assert!(UiClass::FilterButton.is_hit_target());
        assert!(UiClass::OptionTab.is_hit_target());
        assert!(!UiClass::OptionForm.is_hit_target());
        assert!(!UiClass::BreakTimeSequence.is_component());
        assert!(!UiClass::PreEntrySequence.is_component());
        assert!(!UiClass::LanguageWindowActor.is_component());
        assert!(!UiClass::PaymentWindowActor.is_component());
        assert!(!UiClass::EAmEntryRootSequence.is_component());
        assert!(!UiClass::EAmEntryWindowActor.is_component());
        // Step 23: the Galaxy Brave card is a wheel item; its trial icons,
        // the dan list and the dan entrance are not (their own planners).
        assert!(UiClass::GalaxyBraveCard.is_wheel_item());
        assert!(!UiClass::GalaxyBraveIcon.is_wheel_item());
        assert!(!UiClass::GradePanel.is_wheel_item());
        assert!(!UiClass::GradeCard.is_wheel_item());
        assert!(UiClass::GalaxyBraveIcon.is_hit_target());
        assert!(!UiClass::GradePreparePanel.is_hit_target());
        assert!(UiClass::GradePreparePanel.is_component());
    }
}
