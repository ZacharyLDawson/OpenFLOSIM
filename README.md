# <img src="openflosim.svg" alt="OpenFLOSIM" width="390">

OpenFLOSIM is an MIT-licensed Windows desktop simulator for process modelling and engineering studies. Draw a flowsheet, enter known conditions and inspect the balances, assumptions and results.

**Simple** keeps the main flowsheet, component editor, workbook, diagnostics and calculation steps in reach. Select **Advanced** in the top bar for the extended equipment palette, engineering studies, solver controls and limit checks. Both modes use the same project and equations. The app remembers your choice.

**Model status** · Version 0.9.5 is an engineering development build. The models have limited domains and regression tests. They have no independent plant-design or safety validation. Do not rely on the results for protective devices, emergency procedures or operation of real equipment.

## Download for Windows

For the latest published build, get [OpenFLOSIM.exe from the latest release](https://github.com/ZacharyLDawson/OpenFLOSIM/releases/latest) under **Assets**, then run the executable. The main branch can be ahead of published releases. Check the version in the title bar.

## Arrange the workbench

Drag panel dividers to resize. Drag a tab to redock it or right-click for panel actions. Use the triangle to collapse a group, the cross to close a tab and **Panels** to bring it back. Double-click a tab to maximise it. **Esc** or **Restore layout** returns to the split view. **Panels → Reset layout** resets the saved workspace. PFD stays on the main surface. The layout is local to this Windows account and independent of saved projects.

Use the **Equipment** search to narrow the palette. **Project** lists the equipment and streams already on the flowsheet. The **Panels** checkboxes show or hide individual tabs. Click a feed or its stream, then use **Properties → Edit composition**. The adjacent **Mixture** menu includes component search, custom materials, concentration and reference data. The **Components** button beside the composition percentages opens the catalogue. Calculated streams show their results.

## Try a solved flowsheet

Select an example to preview its **PFD**, **BFD** or **P&ID**. Click the preview or **Open example** to start with that view and the solver running. Change an input to recalculate, or use **Stop** to pause updates and **Run** to resume.

| Example | What to try |
| --- | --- |
| Methanol worksheet | Split 1,500 kg/h of 40 wt % methanol and 60 wt % water. Recover 95% of the methanol overhead at 92 wt % purity. The overhead flow is 619.57 kg/h. Bottoms contain 30.00 kg/h of methanol and 850.43 kg/h of water. |
| Recycle & purge | A 1 kg/s fresh feed mixes with 1 kg/s of recycle. A 0.5 kg/s bypass rejoins the heated branch. The purge leaves at 1 kg/s and 30 °C. |
| [Cooling water P&ID](examples/CW-001.ofsim) | Explore eight parallel cooling trains and a common recycle. Zoom in for instrument tags. Loop pressure is unresolved and control signals are schematic. |
| [Humid air recycle](examples/Humid%20air%20recycle.ofsim) | A 110 mol/h feed gives 100 mol/h product, 10 mol/h condensate and 550 mol/h recycle. Inspect the specified component recoveries. This example excludes dew point and cooling duty. |
| [Binary flash](examples/Binary%20flash.ofsim) | At 300 K and 600 kPa absolute, an equimolar propane and n-butane feed of 100 kmol/h gives about 2.802 kmol/h vapour. Select the drum to adjust conditions. |
| [Tank dynamics](examples/Tank%20dynamics.ofsim) | Select the tank and choose **Dynamics → Tank dynamics**. Change inlet flow and try Fill PID, Start-up or Feed trip. |
| [First order reactor](examples/First%20order%20reactor.ofsim) | Compare first-order CSTR and plug-flow conversion at kτ = 1. The two models give 50% and 63.21%. |
| [Heat integration](examples/Heat%20integration.ofsim) | Open **Advanced → Engineering → Rating, pinch & costs**. Change the minimum approach temperature and compare utility requirements. |
| Water mixer | Combine 2 kg/s at 20 °C with 1 kg/s at 80 °C. The outlet is 3 kg/s at 40 °C. Increase the cold feed to 3 kg/s and the outlet becomes 4 kg/s at 35 °C. |
| Pump and valve | Change the pump pressure rise, pipe bore or elevation. Watch the flow change against a fixed outlet pressure. |
| Distillation | Start with 40 mass % benzene and 60 mass % toluene. Compare product compositions as you change the ideal stage count and benzene recovery. |
| Membrane solids | Feed 1,800 L/h of slurry with 1.5 g/L barium sulphate at 1.1 g/cm³ and concentrate the retentate to 30 wt % solids. The feed holds 2.7 kg/h of solids (mass fraction 0.001364). The retentate is 9 kg/h and the permeate 1,971 kg/h. Press **Run** after opening [the saved file](examples/Barium%20sulphate.ofsim). |

**Results & messages** shows products first. A balance error of zero means the inputs and outputs agree. **Stream workbook** includes internal streams. Drag the upper edge of this panel to resize it. Select equipment and open **Show calculation** to follow the substitutions.

## Components and mixtures

Choose **Home → Components** to open the component manager. New projects start with water alone and support 32 components. Remove unused materials on the **Project** tab. Keep at least one material and clear any feed fractions or key-component specifications that use the material first. Double-click a stream or unit to open a movable property editor. Drag its tab to dock it again.

- **Find components** searches 503 liquid records and four gas records. Exact names, formulae and CAS numbers come first. Try `ethane`, `C2H6` or `74-84-0`. Use **Show related results** to include partial matches. Click **Add** to make a material available throughout the project.
- **Custom material** needs only a name in **Mass balance only**. For a molar balance enter molar mass as well. For example, enter Dry air and 28.97 g/mol, leaving density, heat capacity and viscosity at zero. Zero marks missing data. A volume conversion needs density. Full liquid calculations need density, heat capacity and viscosity. Direct gas machine feeds need gas heat capacity and molar mass. For a single compound the optional [PubChem lookup](https://pubchem.ncbi.nlm.nih.gov/pug_rest/PUG_REST_Tutorial.html) sends the entered name over HTTPS using Windows curl. Check the returned formula. It supplies only molecular weight.
- **Feed composition** accepts independent mass or mole percentages. Select the feed, enter a total of 100% and choose **Apply to feed**. Molar units require molecular weights for all nonzero components.
- **Mass concentration** accepts component mass per final liquid volume. Choose a feed, balance fluid and units such as g/L or mg/L. The balance fluid fills the remaining volume using additive liquid volumes. **Apply to feed** stores equivalent mass fractions. Later property changes keep these fractions fixed. Stream results use component mass fraction times mixture density. Workbook CSV concentrations are in kg/m³.
- **Project** displays and edits the constant properties used for calculations. Save the project to retain changes.

The offline catalog contains calculated estimates from [Thermo](https://thermo.readthedocs.io/thermo.chemical.html) at 298.15 K and 101325 Pa and [Laliberté aqueous solution correlations](https://thermo.readthedocs.io/thermo.electrochem.html) at 298.15 K. Regenerate it with `python tools/catalog.py` using thermo 0.6.1 and chemicals 1.5.2. Solution concentrations are mass percentages. A solution is tracked as one bulk material, so dilution does not recalculate its properties. Check phase, miscibility and validity at other conditions separately. The constant-property liquid model omits reactions, dissociation, heat of dilution and phase change.

## Solve a component balance

Select **Mass balance only** to skip pressure and energy calculations. On a column or separator, enable **Specify purity and recovery**. Select a component in a binary feed. Overhead purity uses the total overhead mass as its denominator. The percentage sent to bottoms uses the incoming mass of the selected component. Both entries use percentages from 0 to 100. Enter 5 for a 5% loss to bottoms.

In the full model, pressure warnings preserve independently specified mass flows. A pressure-driven calculation still needs a feasible pressure difference to determine an unknown flow.

Open **Dynamics → Tank dynamics → Inventory projection** to enter initial volume, outflow and elapsed time for a separate constant-density estimate. These inputs do not change the transient simulation.

## Draw and solve

1. Choose **New flowsheet**, select equipment on the left and click the canvas. Click a blue outlet, then click a green inlet, or drag between them. Esc cancels wiring. Release in empty space to leave a loose end.
2. Select a stream. Check **Specified** for values supplied by the exercise and leave unknowns unchecked. Choose kg/s or kg/h and °C, °F or K. The feed editor converts mass and mole percentages.
3. Press **Run**. Click an error to locate its source. Use **Equation Oriented** to free a specification. For example, specify the mixer outlet flow and temperature, then free both inlet flows to solve the two balances together.
4. Save an `.ofsim` file. Export the active drawing as PDF or use **Analysis → Export CSV** for the stream table.

Use Ctrl+Z to undo and Ctrl+Y or Ctrl+Shift+Z to redo. Removing equipment preserves disconnected feed and outlet compositions. Reconnecting a feed restores its specifications. Solving recalculates the product compositions from the new connections.

PFD, BFD and P&ID share equipment positions, pipe bends and endpoints. Notes stay in their own view. Older files use the PFD geometry when opened. Save a copy to retain previous independent layouts. Give related units a common BFD group name. In P&ID, enter stream instrument and valve tags, add a signal line, or use **Flowsheet → Add note**. Drag notes to move them. The inspector controls leader arrows.

**Customize** controls tree navigation, automatic leveling and fluid assumptions. Nearby ports align within 12 screen pixels by default. Hold Alt to bypass snapping. **View** controls the grid, grid snapping and scale bar. Enter physical dimensions and signed elevation in **Pipe details** using the adjacent unit selectors. Moving a symbol changes only the drawing.

## Filtration and membrane solids balances

1. Add the solid under **Components → Custom material**.
2. On **Components → Mass concentration**, tick **Measured mixture density** if the question gives a slurry density, enter the solid concentration and choose **Apply to feed**. Set the feed flow in mass or volume units.
3. Connect a **Separator**, tick **Specify retentate / cake solids**, pick the solid and enter the lower-outlet solids in wt %. Leave capture at 100% for a solids-free permeate or filtrate.
4. Select the separator and open **Show calculation** for the working.

A measured density applies to volume-unit conversions and concentrations on that feed stream. Other streams, pipe pressure drop and pump power use additive component volumes.

## Recycle, purge and bypass

Select a stream and change **Line type**. Use a splitter to send a **Purge** to an outlet or a **Bypass** around equipment to a mixer. The splitter sets the fraction. Mark the line returning upstream as **Recycle** and leave its flow and temperature calculated. Open **Recycle & purge** and select **Stream workbook** to see every branch.

The steady-state solver iterates return flow, composition and available temperature for up to 512 passes. A slowly converging loop can reach this limit. Loop pressures and dependent pressures are unavailable. Other paths can still report hydraulic results.

## Units

Choose a flow unit per stream. Liquid volume uses the current mixture density and molar flow uses component molecular weights. Specify feed composition before entering L/hr or mol/h. Subsequent property changes preserve the specified mass flow. Component balances and CSV exports use labeled mass units.

Select **Density & concentrations** on a stream for component mass per liquid volume, including g/L and g/cm³. **Customize → Fluid data** supports alternative density, heat capacity and viscosity units. Pressure and heat duty selectors apply across a project. PDF exports embed Ubuntu Light for Unicode labels. Unsupported glyphs appear as code points.

## Advanced workflow

- **Analysis → Degrees of freedom** counts independent linear mass and sensible enthalpy equations by rank. It lists one possible set of free variables and inconsistent equations. Pressure constraints are separate. For composition-dependent separations the count is local to the solved split. A zero count alone cannot establish feasibility.
- **Equation Oriented → Set** saves a linear relation between two mass flows. Units for the offset are kg/s. **Adjust** searches between two feasible bounds for a target using bisection. **Optimise** checks an 11 × 11 grid and applies the closest feasible response. **Monte Carlo** samples two independent uniform inputs 100 times with a fixed seed and reports valid cases and percentiles. Adjust and Optimise change project inputs and support Undo.
- Opening a solvable file or completing a valid connected flowsheet starts live updates. **Stop** pauses them. **Run** also reports problems in incomplete models. Leave an inlet temperature free and specify outlet temperature, duty and flow to solve a single-stream exchanger in reverse.
- In **Advanced** or **P&ID**, search the left palette or filter by equipment family. The 64 variants share their family's equations unless a specific model is selected. Drawing a different pump or vessel symbol alone does not supply a manufacturer's curve, dimensions or performance data.
- **Dynamics → Tank dynamics** starts from a solved, well-mixed liquid tank at 50% fill. The transient study has local inlet, discharge, temperature, level PID and trend controls. It pauses when the flowsheet changes. Solve and reload to initialise again. The transient state, design study inputs and sample results last for the session. The .ofsim file stores equipment, fluid data, stream specifications and Set links.

### Thermodynamics and equipment

- **Engineering → Peng–Robinson flash** locates a separator. Select **Mass balance only**, enable the flash on the separator and set temperature and absolute pressure. Add two supported components from **Components → Custom material → Peng–Robinson hydrocarbons**. Ten hydrocarbons are supported. The solver uses zero binary interaction parameters and iterates phase fugacities. It reports a split only when it finds two distinct phases and a converged material balance. Phase density uses the corresponding compressibility factor. There is no general stability analysis, latent duty or multiphase hydraulics. The propane and n-butane regression uses an independent [thermo FlashVL](https://thermo.readthedocs.io/thermo.flash.html) calculation. See the [IDAES cubic equation of state](https://idaes-pse.readthedocs.io/en/stable/explanations/components/property_package/general/eos/cubic.html).
- **Gas machines** support a direct Feed → machine → Outlet circuit, without downstream back-pressure specification. Confirm the gas-phase heat capacity, specify high-to-low pressure ratio and efficiency, and give one boundary temperature. The adiabatic ideal-gas model reports temperature, pressure, density and signed shaft power. It excludes pipe losses and machine maps. [NASA engine theory](https://www.grc.nasa.gov/WWW/k-12/airplane/EngineTheory.pdf)
- **Reactors** use mass-only A → B conversion at equal mass yield. Fixed conversion, first-order isothermal CSTR and PFR models preserve inerts. The ideal A ⇌ B option needs equal molar masses and standard reaction Gibbs energy at the selected temperature. This is a single equilibrium reaction. Heat release and general Gibbs minimisation are outside this model. [IUPAC equilibrium constant](https://goldbook.iupac.org/terms/view/S05915)
- **Engineering → Column design** sizes a binary column at solved compositions using a [McCabe–Thiele construction](https://archive.nptel.ac.in/content/storage2/courses/103103035/module5/lec4.pdf). It assumes a saturated liquid feed, constant relative volatility, constant molar overflow, a total condenser and partial reboiler. The chart includes the reboiler as an ideal stage and reports the feed stage. Packing height uses user-entered height per ideal stage. This separate study leaves the original flowsheet unchanged.
- **Engineering → Rating, pinch & costs** estimates counter-current area and capacity at the entered terminal temperatures and overall heat transfer coefficient. A [heat cascade](https://archive.nptel.ac.in/content/storage2/courses/103107094/module4/lecture2/Problem%20Table%20Analysis.pdf) gives minimum utility targets across solved exchanger process streams. Exchanger capital cost scales with required area. Annual utility costs use entered prices and operating hours.
- **Engineering → Crude assay** converts [specific gravity at 60 °F to API gravity](https://www.eia.gov/tools/glossary/index.php?id=API_gravity) and interpolates sharp volumetric cut yields from a pasted true boiling point curve. CSV output includes optional rates. Supply your own measured curve. There is no built-in assay bank or hydrate, wax, slugging or corrosion model.

## Models and limits

- Steady-state liquid balances use constant heat capacities, additive volumes, mass-weighted viscosity and a 0 °C sensible enthalpy reference. Classroom temperature ranges are 1–95 °C for water and 10–70 °C for benzene and toluene. Methanol and water–methanol feeds use 10–55 °C. Thermal calculations keep these separate from benzene and toluene. [Methanol](https://webbook.nist.gov/cgi/cbook.cgi?ID=C67561&Mask=2) Each project stores editable heat capacity, density and viscosity. Defaults are approximate values near 25 °C. [Water](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Mask=2) · [Benzene](https://webbook.nist.gov/cgi/cbook.cgi?ID=C71432&Mask=2) · [Toluene](https://webbook.nist.gov/cgi/cbook.cgi?ID=C108883&Mask=2)
- Heat exchangers apply a specified net duty to one process stream. Pump power is reported separately from the sensible energy balance. Tanks mix at steady level. **Dynamics** projects tank volume from initial inventory and constant inlet and discharge rates independently of the steady-state solve.
- Pipe pressure uses Darcy–Weisbach friction and elevation, with laminar and Swamee–Jain friction factors blended across transition. Mixers throttle to the lowest delivery pressure. Pumps support a specified rise or a quadratic centrifugal head curve with [speed scaling](https://www.ksb.com/en-global/centrifugal-pump-lexicon/article/pump-affinity-laws-1117584). Valves support a specified pressure drop or liquid Kv with opening characteristics. Filters apply fixed pressure drop. Specify outlet back pressure to solve flow along a single series path. Branches require known flows or split specifications. [EPA hydraulic modeling reference](https://19january2021snapshot.epa.gov/sites/static/files/2020-05/documents/epanet_userss_manual_2.2.0.pdf)
- Splitters divide total flow. Separators apply per-component recoveries. The binary column estimates compositions from a Fenske total-reflux separation factor, constant relative volatility and chosen benzene recovery. Both products return to feed temperature. The shortcut omits finite reflux, vapor equilibrium calculations and condenser and reboiler loads.
- **Safety** compares delivery pressures and velocities with user-entered limits. **Economics** estimates electricity cost from positive shaft demand and an ideal motor. P&ID instrument and signal annotations are schematic. Relief sizing, flare networks, blowdown, emergency shutdown logic, whole-plant dynamics and operator training are outside this release.

Gas records use the existing hydrocarbon molar masses and constant ideal gas heat capacities at 298.15 K from the NIST Chemistry WebBook for [methane](https://webbook.nist.gov/cgi/cbook.cgi?ID=C74828&Mask=1), [ethane](https://webbook.nist.gov/cgi/cbook.cgi?ID=C74840&Mask=1), [propane](https://webbook.nist.gov/cgi/cbook.cgi?ID=C74986&Mask=1) and [n-butane](https://webbook.nist.gov/cgi/cbook.cgi?ID=C106978&Mask=1). Liquid densities and viscosities are deliberately blank for these entries.

## Build on Windows

Install [Rust](https://rustup.rs/) with a Windows linker. From the repository root run

```powershell
cargo test --release --locked
cargo run --release --locked
```

With the standard Windows toolchain, `cargo build --release --locked` produces `target/release/OpenFLOSIM.exe`. Custom targets add their target triple under `target/`.

### Native UI checks

The Windows desktop uses eframe 0.38.1, wgpu and egui_dock 0.23. It loads Segoe UI and Cascadia Mono or Consolas when installed, with bundled fallback fonts. The local theme draws on [fluent-egui](https://github.com/code-leitianshuo/fluent-egui). Set `EGUI_INSPECTION=1` before launch to opt into the egui inspection protocol.

To reproduce the workbench check, open PowerShell in the repository and run

```powershell
foreach ($height in 720, 1080) {
    $env:OPENFLOSIM_UI_CHECK = "$height"
    cargo run --release --locked --features ui-check
}
Remove-Item Env:OPENFLOSIM_UI_CHECK
```

The check uses an isolated layout and sample project. It measures 600 UI frame intervals while cycling a window, expanding and collapsing the project tree and moving the viewport. It saves a timing report and PNG captures of the application surface next to the test executable, then closes. These intervals measure app redraws, not physical display refresh. Run `cargo build --release --locked` afterwards to package the standard executable.

[MIT license](LICENSE)
