# <img src="openflosim.svg" alt="OpenFLOSIM" width="390">

OpenFLOSIM is an open-source Windows desktop simulator for chemical engineering students. Draw a process, specify known values and inspect the mass, component and energy balances behind the answer.

## Try a solved flowsheet

Each example opens with the solver running. Change an input to recalculate, or use **Stop** to pause updates and **Run** to resume.

| Example | What to try |
| --- | --- |
| Methanol worksheet | Split 1,500 kg/h of 40 wt % methanol and 60 wt % water. Recover 95% of the methanol overhead at 92 wt % purity. The overhead flow is 619.57 kg/h. Bottoms contain 30.00 kg/h of methanol and 850.43 kg/h of water. |
| Water mixer | Combine 2 kg/s at 20 °C with 1 kg/s at 80 °C. The outlet is 3 kg/s at 40 °C. Increase the cold feed to 3 kg/s and the outlet becomes 4 kg/s at 35 °C. |
| Pump and valve | Change the pump pressure rise, pipe bore or elevation. Watch the flow change against a fixed outlet pressure. |
| Distillation | Start with 40 mass % benzene and 60 mass % toluene. Compare product compositions as you change the ideal stage count and benzene recovery. |

**Results & messages** shows products first. A balance error of zero means the inputs and outputs agree. **Stream workbook** includes internal streams. Drag the upper edge of this panel to resize it. Select equipment and open **Show calculation** to follow the substitutions.

## Solve a component balance

Select **Mass balance only** to skip pressure and energy calculations. On a column or separator, enable **Specify purity and recovery**. Select a component in a binary feed. Overhead purity uses the total overhead mass as its denominator. The percentage sent to bottoms uses the incoming mass of the selected component. Both entries use percentages from 0 to 100. Enter 5 for a 5% loss to bottoms.

In the full model, pressure warnings preserve independently specified mass flows. A pressure-driven calculation still needs a feasible pressure difference to determine an unknown flow.

## Draw and solve

1. Choose **New flowsheet**, select equipment on the left and click the canvas. Click a blue outlet, then click a green inlet, or drag between them. Esc cancels wiring. Release in empty space to leave a loose end.
2. Select a stream. Check **Specified** for values supplied by the exercise and leave unknowns unchecked. Choose kg/s or kg/h and °C, °F or K. The feed editor converts mass and mole percentages.
3. Press **Run**. Click an error to locate its source. Use **Equation Oriented** to free a specification. For example, specify the mixer outlet flow and temperature, then free both inlet flows to solve the two balances together.
4. Save an `.ofsim` file. Export the active drawing as PDF or use **Analysis → Export CSV** for the stream table.

Use Ctrl+Z to undo and Ctrl+Y or Ctrl+Shift+Z to redo. Removing equipment preserves disconnected feed and outlet compositions. Reconnecting a feed restores its specifications. Solving recalculates the product compositions from the new connections.

The PFD, BFD and P&ID views share one process and keep separate layouts. Give related units a common BFD group name. In P&ID, enter stream instrument and valve tags, add a signal line, or use **Flowsheet → Add note**. Drag notes to move them. The inspector controls leader arrows.

**Customize** controls tree navigation, automatic leveling and fluid assumptions. Nearby ports align within 12 screen pixels by default. Hold Alt to bypass snapping. **View** controls the grid, grid snapping and scale bar. Enter physical dimensions and signed elevation in **Pipe details** using m, mm, cm, ft or in. Moving a symbol changes only the drawing.

## Models and limits

- Steady-state liquid balances use constant heat capacities, additive volumes, mass-weighted viscosity and a 0 °C sensible enthalpy reference. Classroom temperature ranges are 1–95 °C for water and 10–70 °C for benzene and toluene. Methanol and water–methanol feeds use 10–55 °C. Thermal calculations keep these separate from benzene and toluene. [Methanol](https://webbook.nist.gov/cgi/cbook.cgi?ID=C67561&Mask=2) Each project stores editable heat capacity, density and viscosity. Defaults are approximate values near 25 °C. [Water](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Mask=2) · [Benzene](https://webbook.nist.gov/cgi/cbook.cgi?ID=C71432&Mask=2) · [Toluene](https://webbook.nist.gov/cgi/cbook.cgi?ID=C108883&Mask=2)
- Heat exchangers apply a specified net duty to one process stream. Pump power is reported separately from the sensible energy balance. Tanks mix at steady level. **Dynamics** projects tank volume from initial inventory and constant inlet and discharge rates independently of the steady-state solve.
- Pipe pressure uses Darcy–Weisbach friction and elevation, with laminar and Swamee–Jain friction factors blended across transition. Mixers throttle to the lowest delivery pressure. Pumps apply fixed pressure rise, valves and filters fixed pressure drop. Specify outlet back pressure to solve flow along a single series path. Branches require known flows or split specifications. [EPA hydraulic modeling reference](https://19january2021snapshot.epa.gov/sites/static/files/2020-05/documents/epanet_userss_manual_2.2.0.pdf)
- Splitters divide total flow. Separators apply per-component recoveries. The binary column estimates compositions from a Fenske total-reflux separation factor, constant relative volatility and chosen benzene recovery. Both products return to feed temperature. The shortcut omits finite reflux, vapor equilibrium calculations and condenser and reboiler loads.
- **Safety** compares delivery pressures and velocities with user-entered limits. **Economics** estimates electricity cost using shaft power and an ideal motor. P&ID instrument and signal annotations are schematic. These tools support classroom exercises.

## Build on Windows

Install [Rust](https://rustup.rs/) with a Windows linker. From the repository root run

```powershell
cargo test --release --locked
cargo run --release --locked
```

With the standard Windows toolchain, `cargo build --release --locked` produces `target/release/OpenFLOSIM.exe`. Custom targets add their target triple under `target/`.

[MIT license](LICENSE)
