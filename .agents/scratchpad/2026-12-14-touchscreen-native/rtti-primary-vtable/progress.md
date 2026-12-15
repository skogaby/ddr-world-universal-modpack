# Progress: rtti-primary-vtable

- [x] Baseline sweep logs (old code) kept outside the repo; offline Python RTTI census of all
      callers' classes on the seven builds (only OptionTab, OptionElement<int>,
      OptionElement<ArrowColor> and View differ first-vs-primary; View is looked up by name
      only through `rtti_class_name_of_vtable`, unaffected).
- [x] `find_primary_vtables_by_rtti` (batched: one multi-pattern name pass, one 4-aligned COL
      pass, one 8-aligned meta-pointer pass); `find_vtable_by_rtti` wraps it.
- [x] Sweep diff old vs new on 7 builds: the only changed line is `option_tab_vtable` (now the
      primary, e.g. +0x3770E8 @20260915); `derive_option_element_ctor` outputs unchanged.

Status: Complete (uncommitted — maintainer commits manually)
