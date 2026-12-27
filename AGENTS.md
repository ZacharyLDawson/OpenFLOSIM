# OpenFLOSIM

Build an MIT-licensed Windows desktop process simulator for first- through third-year chemical engineering students. Use Rust and egui, with an original, compact light interface. Deliver a standalone executable. Keep README.md empty until requested. The following describes the roadmap as well as the first milestone. Check the code before claiming a feature ships.

## Learning and physics

- Start with steady-state feeds, mixers and outlets. Students should reproduce a worksheet, leave a value unknown and solve forward or backward. Check the example with water at 2 kg/s and 20 °C plus 1 kg/s and 80 °C. Under equal constant heat capacity and adiabatic mixing expect 3 kg/s and 40 °C.
- Keep the calculation engine independent of UI, drawing layout and display units. Track specified, calculated and unknown values. Check total and component mass and energy balances per unit and overall. Report residuals and convergence. Test equations, reverse solves and invalid cases with documented tolerances.
- Show calculation should explain equations, substitutions, units, assumptions and model limits. Flag conflicting fields together and describe what to change. Avoid plausible guesses when inputs or models are missing.
- Offer searchable offline fluids starting with water, benzene and toluene. Convert mass and mole percent and per-field units without changing physical values. Document property sources and validity. Assess CoolProp and verify each supported mixture before enabling it. Only redistribute compatible data and dependencies.
- Extend to tanks, heaters, coolers, exchangers, pumps, valves, pressure-driven flow and phase equilibrium. Support editable pipe defaults and individual length, diameter, roughness and elevation before and after drawing. Screen distance has no physical meaning.
- Run should solve and update on edits until Stop. Add transient operation with time controls, tank accumulation, live valve and feed changes and trends after steady state. Enable modes only when implemented.

## Workspace

- Start with new, open, recent .ofsim projects and a worked example. Provide a classic top toolbar, left project tree and equipment palette, central white 2D flowsheet with optional snap grid and a docked property inspector on the right.
- Use tagged equipment, draggable ports, orthogonal editable routes, loose ends, pan and zoom, optional stream labels and pinned result tables. Keep unfinished drawings quiet until Check or Run. Bottom alarm list should show time, severity, tag, actionable message, jump to the problem and resolved history.
- Share process data across PFD (default), BFD and P&ID. Preserve separate layouts. Support block grouping, piping details, instrument symbols and control connections. Export each view as PDF. Never invent controls or imply engineering certification.
- Keep GitHub main in sync through tested milestones when authorized. Commit Cargo.lock. Exclude build products and credentials. Run cargo fmt, cargo test and cargo build --release and smoke-test the Windows executable.
