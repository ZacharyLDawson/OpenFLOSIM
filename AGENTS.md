# OpenFLOSIM

Build an MIT-licensed Windows desktop process simulator for chemical engineering workflows. Keep Simple mode approachable for students and Advanced mode useful for engineering studies. Share the solver, units and project format across modes. Use Rust, egui, wgpu and egui_dock, with a compact, dark Windows interface and a tabbed command ribbon. Deliver a standalone executable. Keep the GitHub README and logo current. The following describes the roadmap as well as the first milestone. Check the code before claiming a feature ships.

- Preserve older .ofsim projects through serde defaults and aliases. Keep both product ports distinct in splitters, separators and columns.
- Snap nearby connected ports within 12 screen pixels by default. Respect the user threshold and Alt override. Only physical pipe elevation contributes to pressure.
- Keep solved products visible above balance errors. Test the ready-to-run examples, inverse pressure solve and simultaneous mixer balances.
- Explain the scope of series hydraulics, column shortcuts and tank inventory projections in the model guide.

- Keep the executable and window icons in sync with app_icon.png. Use Cargo package metadata in the title and ribbon.
- Test independent hydraulic paths, recycle closure, unit conversion and Unicode PDF text. Never report a synthetic recycle feed pressure as a solved value.

- Keep the custom material form generic. Do not prepopulate example materials. Maintain compatibility with three- and four-component files. Keep project names, molecular weights, composition, split recoveries and workbook columns aligned. Test mass-only bulk materials and multicomponent balances.
- Keep catalog generation reproducible with tools/catalog.py. Only the explicit PubChem action should send a compound name. Test the optional lookup with cargo test --release -- --include-ignored when online.

## Learning and physics

- Start with steady-state feeds, mixers and outlets. Students should reproduce a worksheet, leave a value unknown and solve forward or backward. Check the example with water at 2 kg/s and 20 °C plus 1 kg/s and 80 °C. Under equal constant heat capacity and adiabatic mixing expect 3 kg/s and 40 °C.
- Keep the calculation engine independent of UI, drawing layout and display units. Track specified, calculated and unknown values. Check total and component mass and energy balances per unit and overall. Report residuals and convergence. Test equations, reverse solves and invalid cases with documented tolerances.
- Show calculation should explain equations, substitutions, units, assumptions and model limits. Flag conflicting fields together and describe what to change. Avoid plausible guesses when inputs or models are missing.
- Offer searchable offline fluids including water, benzene, toluene and methanol. Convert mass and mole percent and per-field units without changing physical values. Document property sources and validity. Assess CoolProp and verify each supported mixture before enabling it. Only redistribute compatible data and dependencies.
- Extend to tanks, heaters, coolers, exchangers, pumps, valves, pressure-driven flow and phase equilibrium. Support editable pipe defaults and individual length, diameter, roughness and elevation before and after drawing. Screen distance has no physical meaning.
- Auto-solve feasible connected flowsheets. Run should solve and update on edits until Stop. Add transient operation with time controls, tank accumulation, live valve and feed changes and trends after steady state. Enable modes only when implemented.

## Workspace

- Start with new, open, recent .ofsim projects and a worked example. Provide a classic top toolbar, left project tree and equipment palette, central charcoal 2D flowsheet with optional snap grid and a docked property inspector on the right.
- Use tagged equipment, draggable ports, orthogonal editable routes, loose ends, pan and zoom, optional stream labels and pinned result tables. Keep unfinished drawings quiet until Check or Run. Bottom alarm list should show time, severity, tag, actionable message, jump to the problem and resolved history.
- Share process data across PFD (default), BFD and P&ID. Keep equipment positions, loose ends and bends synchronized. Preserve per-view notes. Support block grouping, piping details, instrument symbols and control connections. Export each view as PDF. Never invent controls or imply engineering certification.
- Keep GitHub main in sync through tested milestones when authorized. Commit Cargo.lock. Exclude build products and credentials. Run cargo fmt, cargo test and cargo build --release and smoke-test the Windows executable.

- Start blank projects with water only. Resolve chemical identities by name after component removal. Keep mass concentration and fraction conversions consistent with additive volumes.

- Use the local theme and Windows font fallbacks. Keep equipment symbols neutral and high contrast on both the dark canvas and white PDF pages. Keep the layout separate from project files and undo history.
- Test dock restore, component search by formula and CAS, and the native animation check described in the README at both supported test sizes.

## Engineering development

- In mass-only mode a named material is sufficient. Require molar mass for mole units and density for volume conversions. Never silently substitute water properties for missing values. Keep the humid-air recycle case as a regression.
- Preserve the distinction between drawing variants, equipment-family equations and independent design studies. Explain the input data and limitations next to each model. Keep signed gas shaft work separate from pumping power.
- Check linear constraint rank, conflicting links, reverse solutions, split assumptions and recycle closure. Never label a partial degrees-of-freedom count as proof of convergence.
- Verify flash results against an independent reference. Keep unverified phase splits, plant-wide dynamics, rate-based equipment design and protective system sizing out of feature claims. Record model sources and tolerances.
- Preserve the user's local projects. Stage only intentional source and example files. Keep versioned release builds and development snapshots clearly distinguished.
