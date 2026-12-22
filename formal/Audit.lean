import TimeProofs
import Lean

/- Check the actual dependency closure of every registered theorem. This
   includes imported helper declarations and rejects unchecked proof holes
   and native decision oracles even when hidden behind a definition. -/
open Lean in
run_cmd do
  let text ← IO.FS.readFile "../docs/reference/algorithms.json"
  let registry ← IO.ofExcept (Json.parse text)
  let entries ← IO.ofExcept (registry.getObjValAs? (Array Json) "algorithms")
  if entries.isEmpty then throwError "empty algorithm catalog"
  let mut checked : NameSet := {}
  for entry in entries do
    let proofs ← IO.ofExcept (entry.getObjValAs? (Array String) "proofs")
    if proofs.isEmpty then throwError "missing mathematical contract"
    for proof in proofs do
      let name := Name.str `TimeProofs proof
      unless checked.contains name do
        let some (.thmInfo _) := (← getEnv).find? name
          | throwError "missing theorem {name}"
        let axioms ← collectAxioms name
        for ax in axioms do
          unless #[`propext, `Quot.sound, `Classical.choice].contains ax do
            throwError "{name} relies on disallowed axiom {ax}"
        checked := checked.insert name
  logInfo m!"Checked {checked.toList.length} distinct theorems for {entries.size} algorithms"
