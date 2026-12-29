# The Beatle Band development guide

These rules apply to all first-party code in the repository. Before editing a
module, review its tests and the contract it exposes to other components.

## Language and architecture

- Write all project code and Markdown in English. This includes file names,
  identifiers, comments, diagnostics, examples and developer tools. Preserve
  original game text, localized resources, format identifiers and third-party files.
- Use stable Rust, edition 2024, for port logic and new tools. Reserve Python
  for external tool integration and C/C++ for PS3Recomp output or required ABI
  adapters. Implement operations in Rust whenever possible. Keep the C/C++
  boundary limited to native API data exchange. Interpret guest memory and
  implement UI behavior in Rust.
- Organize the workspace by responsibility. Create a crate when components
  share a meaningful contract. Keep modules small and cohesive. Avoid empty
  layers for speculative features.
- The CLI parses arguments, coordinates operations and presents results.
  Domain logic takes data and returns values or errors. Keep files, processes,
  system clocks and devices outside pure logic.
- Keep `main.rs` and `lib.rs` short. Split files with unrelated reasons to
  change. Separate reading, validation and presentation into named operations.
- Define the owner and lifetime of each piece of state. Pass dependencies
  explicitly. Avoid mutable globals, circular references and callback chains
  that obscure control flow.
- Keep PS3Recomp details behind a narrow interface. Isolate unsafe FFI in an
  adapter with documented safety reasoning, ABI-compatible types and tests
  for bounds and memory ownership. Forbid `unsafe_code` elsewhere.

## UI identity and interaction

- Resolve screens and components through validated game objects, panel
  directories, names, types, ownership and stable IDs. Bind new controls to
  explicit IDs and state in the Rust UI model.
- Never infer identity, state, focus, roles or actions from screen positions,
  world coordinates, pixel colors, screenshots, draw order or fixed hit boxes.
  Never use these heuristics as a fallback to hide or replace native elements.
- Use geometry only for layout, rendering and pointer hit testing. Derive
  bounds from the component's current transform or the same layout that
  draws it. Dispatch actions to the resolved component or model ID.
- If a binding cannot be validated, preserve the native UI and report the
  missing binding. Test that moving or resizing a component preserves its
  identity and behavior.
- Resolve labels through the game's active locale. Keep port-specific
  translations in the same localization layer.

## Names that explain intent

- Use UpperCamelCase for types, structs, enums and traits, snake_case for
  functions, variables, modules and files, and SCREAMING_SNAKE_CASE for
  constants. Use established format terminology such as ELF, PPU, SPU and TLS.
- Name types after concepts and functions after operations. Use predicates for
  booleans. Name files after their contents. Examples include `ExecutableHeader`,
  `read_program_headers`, `has_prx_parameters` and `section_table.rs`.
- Express units and coordinate systems in names or types. Distinguish
  `file_offset_bytes` from `virtual_address` and `audio_time_ms` from
  `rendered_frame_count`. Use distinct types when mixing units could fail silently.
- Avoid generic names such as `utils`, `common`, `manager`, `process`, `tmp`
  or `data` when a precise name exists. Avoid local abbreviations and
  redundant context.

## Control flow, errors and tests

- Prefer short single-purpose functions, early returns and exhaustive matches.
  Favor composition and Rust structs over class hierarchies. Introduce traits
  for shared behavior.
- Return `Result` for recoverable errors. Include context in errors. Check
  bounds and overflow before reading binary input. Avoid `unwrap`, `expect`
  and `panic` on paths that depend on external input.
- Document public contracts, surprising decisions and invariants. Explain the
  reason for constraints in comments. Update the user guide when interfaces change.
- Test observable behavior with deterministic synthetic examples. Cover valid
  inputs, boundaries and errors. Add a regression test for each bug fix.
  Rust tests must run without a copy of the game.
- Run these checks from the repository root before handing off changes.

~~~powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
~~~

For PS3Recomp integration changes, also run `.\tools\check_native.cmd full`.
Explain any checks you could not run. Leave generated code and clones in
`references/` untouched. Keep game images, executables and local results out of Git.
