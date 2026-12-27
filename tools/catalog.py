"""Regenerate classroom reference liquids with thermo 0.6.1 and chemicals 1.5.2."""
import json
from pathlib import Path
from math import isfinite
from thermo import Chemical
from thermo.electrochem import Laliberte_density, Laliberte_viscosity, Laliberte_heat_capacity
from chemicals.viscosity import (mu_data_VN3, mu_data_VDI_PPDS_7,
                                 mu_data_Perrys_8E_2_313, mu_data_Dutt_Prasad)

rows = []
def add(name, reference, mw, rho, cp, mu):
    if all(isfinite(x) and 0 < x <= 1e6 for x in (rho, cp, mu)):
        rows.append(dict(name=name, reference=reference, mw=mw, rho=round(rho,5),
                         cp=round(cp,7), mu=round(mu,7)))

ids = set().union(*(table.index for table in
    [mu_data_VN3, mu_data_VDI_PPDS_7, mu_data_Perrys_8E_2_313, mu_data_Dutt_Prasad]))
for cas in sorted(ids - {"7732-18-5","71-43-2","108-88-3","67-56-1"}):
    try:
        c = Chemical(cas, T=298.15, P=101325)
        if c.phase == "l" and c.Tm and c.Tb and c.Tm < 298.15 < c.Tb:
            add(c.name, f"{cas} · {c.formula}", c.MW, c.rho, c.Cp/1000, c.mu*1000)
    except (ValueError, TypeError, LookupError):
        continue

for name, cas, formula in [
    ("Hydrochloric acid", "7647-01-0","HCl"),("Sodium chloride","7647-14-5","NaCl"),
    ("Sodium hydroxide","1310-73-2","NaOH"),("Sulfuric acid","7664-93-9","H2SO4"),
    ("Potassium chloride","7447-40-7","KCl"),("Calcium chloride","10043-52-4","CaCl2")]:
    for pct in (5,10,15,20):
        args = (298.15, [pct/100], [cas])
        add(f"{name} {pct}% aq.", f"{formula} · wt% · Laliberté", 0,
            Laliberte_density(*args), Laliberte_heat_capacity(*args)/1000,
            Laliberte_viscosity(*args)*1000)
rows.sort(key=lambda row: row["name"].casefold())
Path("src/catalog.json").write_text(json.dumps(rows,indent=2,ensure_ascii=False)+"\n",encoding="utf8")
print(len(rows))
