use super::{BuiltinProfile, MacroDefinition, MacroLimits, MacroProfile};

impl MacroProfile {
    pub fn builtin(profile: BuiltinProfile) -> Self {
        let (id, definitions) = match profile {
            BuiltinProfile::MathDefault => ("math.default", vec![]),
            BuiltinProfile::PhysicsQuantum => (
                "physics.quantum",
                vec![
                    MacroDefinition::new("\\bra", 1, "\\left\\langle #1 \\right|"),
                    MacroDefinition::new("\\ket", 1, "\\left| #1 \\right\\rangle"),
                    MacroDefinition::new("\\braket", 1, "\\left\\langle #1 \\right\\rangle"),
                    MacroDefinition::new("\\expect", 1, "\\left\\langle #1 \\right\\rangle"),
                    MacroDefinition::new("\\commutator", 2, "\\left[ #1, #2 \\right]"),
                ],
            ),
            BuiltinProfile::PhysicsRelativity => (
                "physics.relativity",
                vec![
                    MacroDefinition::new("\\covder", 2, "\\nabla_{#1} #2"),
                    MacroDefinition::new("\\Lie", 1, "\\mathcal{L}_{#1}"),
                ],
            ),
            BuiltinProfile::ScienceUnits => (
                "science.units",
                vec![
                    MacroDefinition::new("\\qty", 2, "#1\\,\\mathrm{#2}"),
                    MacroDefinition::new("\\unit", 1, "\\mathrm{#1}"),
                    MacroDefinition::new("\\SI", 2, "#1\\,\\mathrm{#2}"),
                ],
            ),
        };
        Self::new(id, 1, definitions, MacroLimits::default())
            .expect("built-in macro profiles are statically valid")
    }
}
