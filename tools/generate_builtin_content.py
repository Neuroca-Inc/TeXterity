#!/usr/bin/env python3
"""Generate TeXterity's reviewed, deterministic built-in v1 content assets.

The generated TOML is checked in. Runtime code never invokes this script.
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

from authored_formulas import EXTENSIONS


ROOT = Path(__file__).resolve().parents[1]
GENERATED = ROOT / "content" / "generated"
CORPUS = ROOT / "content" / "corpus"
TESTS = ROOT / "content" / "tests"


def q(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def array(values: list[str]) -> str:
    return "[" + ", ".join(q(value) for value in values) + "]"


# Each family carries multiple independently authored structures. Placeholders
# vary surface atoms without changing the taught construct.
LESSONS = [
    ("foundation.grouping", "foundation", "Group with Braces", "Use braces to make argument boundaries explicit.", "syntax.group", [r"{@v@+@w@}", r"@v@^{{@n@+1}}", r"\mathrm{@v@@w@}", r"\sqrt{@v@+@w@}", r"\overline{@v@@w@}"], ["foundation", "grouping"]),
    ("foundation.superscript", "foundation", "Raise the Power", "Superscripts and upper indices.", "scripts.superscript", [r"@v@^{2}", r"@v@^{@n@}", r"e^{@v@}", r"@v@^{@w@+1}", r"(@v@+@w@)^{2}"], ["foundation", "scripts"]),
    ("foundation.subscript", "foundation", "Index Below", "Attach lower indices and labels.", "scripts.subscript", [r"@v@_{@n@}", r"@v@_{@w@+1}", r"a_{@v@@w@}", r"@v@_{i,j}", r"@v@_{\mathrm{max}}"], ["foundation", "scripts"]),
    ("foundation.fractions", "foundation", "Build Fractions", "Group numerators and denominators structurally.", "structure.fraction", [r"\frac{@v@}{@w@}", r"\dfrac{1}{@n@}", r"\tfrac{@v@+1}{2}", r"\binom{@n@}{2}", r"\frac{@v@^{2}}{1+@w@}"], ["foundation", "fractions"]),
    ("foundation.roots", "foundation", "Roots and Radicals", "Write square and indexed roots.", "structure.root", [r"\sqrt{@v@}", r"\sqrt{@v@+@w@}", r"\sqrt[3]{@v@}", r"\sqrt[@n@]{1+@v@}", r"\sqrt{\frac{@v@}{@w@}}"], ["foundation", "roots"]),
    ("foundation.operators", "foundation", "Operators with Limits", "Attach bounds to sums, products, and limits.", "operator.large", [r"\sum_{i=1}^{@n@} i", r"\prod_{i=1}^{@n@} a_i", r"\lim_{@v@\to 0}\frac{\sin @v@}{@v@}", r"\coprod_{i=1}^{@n@} A_i", r"\sup_{@v@\in S} f(@v@)"], ["foundation", "operators"]),
    ("foundation.delimiters", "foundation", "Delimit the Structure", "Scale parentheses, norms, floors, and ceilings.", "delimiter.scalable", [r"\left(\frac{@v@}{@w@}\right)", r"\left\lVert @v@\right\rVert", r"\left\lfloor @v@\right\rfloor", r"\left\lceil @v@\right\rceil", r"\left\langle @v@,@w@\right\rangle"], ["foundation", "delimiters"]),
    ("foundation.relations", "foundation", "Relations and Arrows", "Express comparison, maps, and implication.", "relation.arrows", [r"@v@\leq @w@", r"@v@\neq @w@", r"f:@v@\mapsto @v@^{2}", r"A\Longrightarrow B", r"@v@\xrightarrow{f}@w@"], ["foundation", "relations"]),
    ("foundation.accents", "foundation", "Accents and Alphabets", "Mark vectors, estimates, and named spaces.", "accent.annotation", [r"\hat{@v@}", r"\vec{@v@}", r"\overline{@v@@w@}", r"\mathbb{R}^{@n@}", r"\mathcal{F}(@v@)"], ["foundation", "accents"]),
    ("intermediate.text-spacing", "intermediate", "Text and Spacing", "Mix explanatory text and deliberate spacing into math.", "text.spacing", [r"@v@\quad\text{for }@v@>0", r"@v@\,@w@", r"@v@\;@w@", r"@v@\!@w@", r"\operatorname{rank}(A)=@n@"], ["intermediate", "text"]),
    ("intermediate.matrices", "intermediate", "Matrix Environments", "Construct common matrix delimiters and entries.", "environment.matrix", [r"\begin{matrix}@v@&@w@\\1&@n@\end{matrix}", r"\begin{pmatrix}@v@&1\\0&@w@\end{pmatrix}", r"\begin{bmatrix}1&@v@\\@w@&@n@\end{bmatrix}", r"\begin{vmatrix}@v@&@w@\\1&2\end{vmatrix}", r"\begin{smallmatrix}@v@&@w@\\0&1\end{smallmatrix}"], ["intermediate", "matrices"]),
    ("intermediate.cases", "intermediate", "Arrays and Cases", "Align columns and piecewise definitions.", "environment.array", [r"f(@v@)=\begin{cases}@v@^{2},&@v@\geq0\\-@v@,&@v@<0\end{cases}", r"\begin{array}{cc}@v@&@w@\\1&@n@\end{array}", r"\left\{\begin{array}{ll}@v@+@w@&@v@>0\\0&@v@\leq0\end{array}\right.", r"\begin{Bmatrix}@v@\\@w@\end{Bmatrix}", r"\begin{Vmatrix}@v@&@w@\\0&1\end{Vmatrix}"], ["intermediate", "arrays"]),
    ("intermediate.aligned", "intermediate", "Aligned Derivations", "Write multiline derivations with alignment points.", "environment.multiline", [r"\begin{aligned}@v@+@w@&=@n@\\@v@-@w@&=1\end{aligned}", r"\begin{gathered}@v@=@w@+1\\@w@=@n@\end{gathered}", r"\begin{aligned}f(@v@)&=@v@^{2}\\f'(@v@)&=2@v@\end{aligned}", r"\begin{aligned}A&=B\\&=C\end{aligned}", r"\begin{array}{rcl}@v@&=&@w@\\@w@&=&@n@\end{array}"], ["intermediate", "multiline"]),
    ("intermediate.derivatives", "intermediate", "Many Derivatives", "Distinguish ordinary, partial, and variational derivatives.", "analysis.derivative", [r"\frac{d@v@}{d@w@}", r"\frac{\partial f}{\partial @v@}", r"\frac{D @v@}{D t}", r"\frac{\delta S}{\delta \phi}", r"\nabla_{\mu}T^{\mu\nu}"], ["intermediate", "calculus"]),
    ("intermediate.integrals", "intermediate", "Integral Families", "Set bounds and measures for several integral types.", "analysis.integral", [r"\int_{0}^{1}@v@^{@n@}\,d@v@", r"\iint_{D} f(@v@,@w@)\,dA", r"\iiint_{V}\rho\,dV", r"\oint_{C}\mathbf{F}\cdot d\mathbf{r}", r"\int_{-\infty}^{\infty}e^{-@v@^{2}}\,d@v@"], ["intermediate", "calculus"]),
    ("intermediate.series", "intermediate", "Series and Products", "Write infinite sequences, products, and asymptotics.", "analysis.series", [r"\sum_{k=0}^{\infty}@v@^{k}", r"\prod_{k=1}^{@n@}(1+a_k)", r"@v@_n\to @v@", r"f(@v@)=\sum_{n=0}^{\infty}a_n@v@^n", r"@v@=O(@w@^{@n@})"], ["intermediate", "series"]),
    ("intermediate.probability", "intermediate", "Probability Notation", "Typeset events, expectations, and distributions.", "probability.notation", [r"\mathbb{P}(X\leq @v@)", r"\mathbb{E}[X]=\mu", r"\operatorname{Var}(X)=\sigma^{2}", r"\operatorname{Cov}(X,Y)", r"p(@v@\mid @w@)=\frac{p(@v@,@w@)}{p(@w@)}"], ["intermediate", "probability"]),
    ("intermediate.optimization", "intermediate", "Optimization and ODEs", "Express extrema, constraints, and differential equations.", "optimization.notation", [r"@v@^{*}=\arg\min_{@v@} f(@v@)", r"\max_{@v@\in S} g(@v@)", r"\dot{@v@}=f(@v@,t)", r"@v@''+\omega^{2}@v@=0", r"\left.@v@(t)\right|_{t=0}=@w@"], ["intermediate", "optimization"]),
    ("advanced-math.sets-logic", "advanced-math", "Sets and Logic", "Combine quantifiers, membership, and entailment.", "logic.set", [r"@v@\in A\cap B", r"A\subseteq B", r"\forall @v@\in A\;\exists @w@\in B", r"P\land Q\Longrightarrow R", r"\Gamma\vdash P\qquad\mathcal{M}\models P"], ["advanced-math", "logic"]),
    ("advanced-math.algebra", "advanced-math", "Algebraic Structures", "Name quotients, homomorphisms, and actions.", "algebra.structure", [r"G/H", r"\ker f\cong N", r"R[@v@]/(@v@^{@n@})", r"M\otimes_R N", r"\operatorname{Aut}(G)"], ["advanced-math", "algebra"]),
    ("advanced-math.categories", "advanced-math", "Categories and Exactness", "Write functors, natural maps, and exact sequences.", "category.notation", [r"F:\mathcal{C}\to\mathcal{D}", r"\eta:F\Longrightarrow G", r"0\to A\to B\to C\to0", r"\operatorname{Hom}_{\mathcal{C}}(A,B)", r"G\circ F"], ["advanced-math", "category-theory"]),
    ("advanced-math.number-theory", "advanced-math", "Number Theory", "Use congruences, divisibility, and valuations.", "number_theory.notation", [r"a\equiv b\pmod{@n@}", r"a\mid b", r"\gcd(a,b)=1", r"v_p(@v@@w@)=@n@", r"\left(\frac{a}{p}\right)"], ["advanced-math", "number-theory"]),
    ("advanced-math.manifolds", "advanced-math", "Manifolds and Bundles", "Name charts, tangent spaces, and connections.", "geometry.manifold", [r"(U,\varphi)\subset M", r"T_pM", r"T_p^{*}M", r"\pi:E\to M", r"\nabla_XY"], ["advanced-math", "geometry"]),
    ("advanced-math.forms", "advanced-math", "Differential Forms", "Write wedges, pullbacks, and Lie derivatives.", "geometry.forms", [r"\omega\in\Omega^{@n@}(M)", r"d\omega=0", r"\alpha\wedge\beta", r"f^{*}\omega", r"\mathcal{L}_X\omega"], ["advanced-math", "geometry"]),
    ("advanced-math.topology", "advanced-math", "Topology and Homology", "Represent fundamental groups and chain complexes.", "topology.notation", [r"\pi_1(X,@v@_0)", r"H_{@n@}(X;R)", r"H^{@n@}(X;R)", r"C_{n+1}\xrightarrow{\partial}C_n\xrightarrow{\partial}C_{n-1}", r"\partial^{2}=0"], ["advanced-math", "topology"]),
    ("advanced-math.functional", "advanced-math", "Functional Analysis", "Write norms, pairings, and operator bounds.", "analysis.functional", [r"\lVert @v@\rVert_{p}", r"\langle f,g\rangle_{L^{2}}", r"@v@_n\rightharpoonup @v@", r"T:X\to Y", r"\lVert T\rVert=\sup_{\lVert @v@\rVert=1}\lVert T@v@\rVert"], ["advanced-math", "analysis"]),
    ("advanced-math.special", "advanced-math", "Transforms and Special Functions", "Use transform, Gamma, and zeta notation.", "analysis.special", [r"\mathcal{F}\{f\}(\xi)", r"\mathcal{L}\{f\}(s)", r"\Gamma(@v@)=\int_0^{\infty}t^{@v@-1}e^{-t}\,dt", r"\zeta(s)=\sum_{n=1}^{\infty}n^{-s}", r"P_{@n@}(@v@)"], ["advanced-math", "special-functions"]),
    ("advanced-physics.tensors", "advanced-physics", "Tensor Indices", "Place dense upper and lower tensor indices.", "tensor.notation", [r"T^{\mu}{}_{\nu}", r"R^{\rho}{}_{\sigma\mu\nu}", r"A_{(\mu\nu)}", r"B_{[\mu\nu]}", r"T^{\mu\nu}g_{\nu\rho}"], ["advanced-physics", "relativity"]),
    ("advanced-physics.relativity", "advanced-physics", "Curvature and Gravity", "Write covariant field equations and line elements.", "relativity.notation", [r"\nabla_{\mu}T^{\mu\nu}=0", r"G_{\mu\nu}+\Lambda g_{\mu\nu}=8\pi G T_{\mu\nu}", r"ds^{2}=g_{\mu\nu}dx^{\mu}dx^{\nu}", r"\Gamma^{\rho}_{\mu\nu}", r"R_{\mu\nu}-\frac12 Rg_{\mu\nu}=0"], ["advanced-physics", "relativity"]),
    ("advanced-physics.quantum-states", "advanced-physics", "Quantum States", "Typeset bras, kets, and inner products.", "quantum.braket", [r"\bra{\psi}", r"\ket{\phi}", r"\braket{\phi|\psi}", r"\bra{\psi}\hat{H}\ket{\psi}", r"\ket{\psi}=\sum_n c_n\ket{n}"], ["advanced-physics", "quantum"]),
    ("advanced-physics.quantum-operators", "advanced-physics", "Quantum Operators", "Write commutators, traces, and tensor products.", "quantum.operator", [r"[\hat{x},\hat{p}]=i\hbar", r"\{A,B\}=AB+BA", r"\rho=\ket{\psi}\bra{\psi}", r"\operatorname{Tr}(\rho)=1", r"\mathcal{H}_A\otimes\mathcal{H}_B"], ["advanced-physics", "quantum"]),
    ("advanced-physics.qft", "advanced-physics", "Fields and Path Integrals", "Express actions, fields, and propagators.", "qft.notation", [r"\mathcal{Z}=\int\mathcal{D}\phi\,e^{iS[\phi]/\hbar}", r"\mathcal{L}=\frac12\partial_\mu\phi\partial^\mu\phi-V(\phi)", r"\bar{\psi}(i\gamma^{\mu}\partial_{\mu}-m)\psi", r"\langle0|T\{\phi(@v@)\phi(@w@)\}|0\rangle", r"F_{\mu\nu}=\partial_\mu A_\nu-\partial_\nu A_\mu"], ["advanced-physics", "qft"]),
    ("advanced-physics.classical", "advanced-physics", "Classical Fields", "Write mechanics and electromagnetic systems.", "physics.classical", [r"\frac{d}{dt}\frac{\partial L}{\partial \dot{@v@}}-\frac{\partial L}{\partial @v@}=0", r"\nabla\cdot\mathbf{E}=\frac{\rho}{\varepsilon_0}", r"\nabla\times\mathbf{B}=\mu_0\mathbf{J}", r"H=\sum_i p_i\dot{q}_i-L", r"\Box\phi=0"], ["advanced-physics", "classical-physics"]),
    ("advanced-physics.continuum", "advanced-physics", "Continuum and Statistical Physics", "Express stress, flow, and ensembles.", "physics.continuum", [r"\rho\left(\frac{\partial\mathbf{v}}{\partial t}+\mathbf{v}\cdot\nabla\mathbf{v}\right)=-\nabla p", r"\sigma_{ij}=C_{ijkl}\varepsilon_{kl}", r"Z=\sum_s e^{-\beta E_s}", r"S=-k_B\sum_i p_i\ln p_i", r"dU=T\,dS-p\,dV"], ["advanced-physics", "continuum"]),
    ("advanced-physics.chemistry", "advanced-physics", "Chemical Equations", "Use native mhchem reaction notation.", "chemistry.mhchem", [r"\ce{Fe^{2+} + 2e- -> Fe}", r"\ce{2H2 + O2 -> 2H2O}", r"\ce{N2 + 3H2 <=> 2NH3}", r"\ce{^{14}_{6}C -> ^{14}_{7}N + e-}", r"\ce{A ->[k_1] B}"], ["advanced-physics", "chemistry"]),
    ("advanced-physics.units", "advanced-physics", "Units and Astrophysics", "Format physical values, units, and astrophysical constants.", "units.physical", [r"\pu{1.5e-3 mol//L}", r"\pu{@n@ m s-1}", r"\pu{9.81 m//s2}", r"G=\pu{6.674e-11 m3//kg s2}", r"c=\pu{2.998e8 m//s}"], ["advanced-physics", "units", "astrophysics"]),
]

_defined_slugs = {lesson[0] for lesson in LESSONS}
if _defined_slugs != set(EXTENSIONS):
    raise RuntimeError(
        "authored extension families differ from lesson families: "
        f"missing={sorted(_defined_slugs - set(EXTENSIONS))}, "
        f"extra={sorted(set(EXTENSIONS) - _defined_slugs)}"
    )
LESSONS = [
    (slug, track, title, description, capability, formulas + EXTENSIONS[slug], tags)
    for slug, track, title, description, capability, formulas, tags in LESSONS
]
if any(len(lesson[5]) != 14 for lesson in LESSONS):
    raise RuntimeError("each lesson must provide exactly fourteen reviewed formula structures")


CAPABILITIES = [
    ("symbol.literal", "native"), ("syntax.group", "native"),
    ("scripts.superscript", "native"), ("scripts.subscript", "native"),
    ("structure.fraction", "native"), ("structure.root", "native"),
    ("operator.large", "native"), ("delimiter.scalable", "native"),
    ("relation.arrows", "native"), ("accent.annotation", "native"),
    ("alphabet.math", "native"), ("text.spacing", "native"),
    ("environment.matrix", "native"), ("environment.array", "native"),
    ("environment.multiline", "native"), ("analysis.derivative", "native"),
    ("analysis.integral", "native"), ("analysis.series", "native"),
    ("probability.notation", "native"), ("optimization.notation", "native"),
    ("logic.set", "native"), ("algebra.structure", "native"),
    ("category.notation", "native"), ("number_theory.notation", "native"),
    ("geometry.manifold", "native"), ("geometry.forms", "native"),
    ("topology.notation", "native"), ("analysis.functional", "native"),
    ("analysis.special", "native"), ("tensor.notation", "native"),
    ("relativity.notation", "native"), ("quantum.braket", "macro-expanded"),
    ("quantum.operator", "native"), ("qft.notation", "native"),
    ("physics.classical", "native"), ("physics.continuum", "native"),
    ("chemistry.mhchem", "native"), ("units.physical", "native"),
    ("proof.tree", "native"),
]

TRACK_ENTRY_PREREQUISITE = {
    "intermediate": "skill.foundation.accents",
    "advanced-math": "skill.intermediate.optimization",
    "advanced-physics": "skill.advanced-math.special",
}


# These lesson skills are source-production skills: their exact construct is
# not always recoverable from pixels alone. Their exercises therefore carry an
# explicit prompt contract instead of relying on the rendered formula to imply
# hidden braces, spacing commands, or environment names.
SOURCE_OBJECTIVE_FAMILIES = {
    "foundation.grouping",
    "foundation.delimiters",
    "intermediate.text-spacing",
    "intermediate.matrices",
    "intermediate.cases",
    "intermediate.aligned",
    "advanced-physics.chemistry",
    "advanced-physics.units",
}

EXACT_SOURCE_EXERCISE_INDEX = 13

TEXT_SPACING_COMMANDS = {
    r"\text",
    r"\operatorname",
    r"\,",
    r"\:",
    r"\;",
    r"\!",
    r"\quad",
    r"\qquad",
    r"\displaystyle",
    r"\textstyle",
    r"\phantom",
    r"\vphantom",
    r"\hphantom",
    r"\smash",
    r"\mathrm",
    r"\mathbf",
    r"\mathit",
    r"\mathbb",
    r"\mathcal",
    r"\mathfrak",
    r"\mathsf",
    r"\mathtt",
    r"\boldsymbol",
}

ARRAY_ENVIRONMENTS = {
    "array",
    "matrix",
    "pmatrix",
    "bmatrix",
    "Bmatrix",
    "vmatrix",
    "Vmatrix",
    "smallmatrix",
    "cases",
}


def source_commands(source: str) -> list[str]:
    """Return control words/symbols in authored order, without expanding them."""
    return re.findall(r"\\[A-Za-z]+|\\[^A-Za-z\s]", source)


def inline_requirement(
    kind: str,
    skill: str,
    selector: str,
    label: str,
    **values: str | int,
) -> str:
    fields = [
        f"kind = {q(kind)}",
        f"skill = {q(skill)}",
        f"selector = {q(selector)}",
        f"label = {q(label)}",
    ]
    fields.extend(
        f"{name} = {q(value) if isinstance(value, str) else value}"
        for name, value in values.items()
    )
    return "{ " + ", ".join(fields) + " }"


def occurrence_label(label: str, occurrence: int, total: int) -> str:
    if total == 1:
        return label
    return f"{label} ({occurrence + 1} of {total})"


def source_requirements(slug: str, source: str, skill: str) -> list[str]:
    if slug == "foundation.grouping":
        return [
            inline_requirement(
                "explicit_group",
                skill,
                "kind:group#0",
                "group the highlighted expression with {...}",
            )
        ]
    if slug == "foundation.delimiters":
        commands = source_commands(source)
        pair_count = commands.count(r"\left")
        if pair_count != commands.count(r"\right"):
            raise RuntimeError(f"unbalanced scalable delimiters in source: {source}")
        return [
            inline_requirement(
                "command",
                skill,
                # A scalable delimiter is represented by one Delimited tutor
                # node linked to \left; \right is verified within that scope.
                f"command:left#{occurrence}",
                occurrence_label(
                    f"use {command} for scalable delimiters", occurrence, pair_count
                ),
                command=command,
                minimum=1,
            )
            for occurrence in range(pair_count)
            for command in (r"\left", r"\right")
        ]
    if slug == "intermediate.text-spacing":
        commands = [
            command
            for command in dict.fromkeys(source_commands(source))
            if command in TEXT_SPACING_COMMANDS
        ]
        return [
            inline_requirement(
                "command",
                skill,
                f"command:{command}#{occurrence}",
                occurrence_label(
                    f"use the source construct {command}",
                    occurrence,
                    source_commands(source).count(command),
                ),
                command=command,
                minimum=1,
            )
            for command in commands
            for occurrence in range(source_commands(source).count(command))
        ]
    if slug in {"intermediate.matrices", "intermediate.cases", "intermediate.aligned"}:
        environments = re.findall(r"\\begin\{([^}]+)\}", source)
        # Environment nodes are appended to the tutor tree when their closing
        # tag is parsed. Use that post-order, not source-opening order, when
        # assigning kind occurrences (notably equation + split nesting).
        closed_environments = re.findall(r"\\end\{([^}]+)\}", source)
        if sorted(environments) != sorted(closed_environments):
            raise RuntimeError(f"unbalanced environment source: {source}")

        def environment_kind(environment: str) -> str:
            return "array" if environment in ARRAY_ENVIRONMENTS else "equation_group"

        def environment_selector(environment: str, closing_index: int) -> str:
            kind = environment_kind(environment)
            occurrence = sum(
                environment_kind(closed) == kind
                for closed in closed_environments[:closing_index]
            )
            return f"kind:{kind}#{occurrence}"

        return [
            inline_requirement(
                "environment",
                skill,
                environment_selector(environment, closing_index),
                occurrence_label(
                    f"use the {environment} environment",
                    closed_environments[:closing_index].count(environment),
                    closed_environments.count(environment),
                ),
                environment=environment,
                minimum=1,
            )
            for closing_index, environment in enumerate(closed_environments)
        ]
    if slug == "advanced-physics.chemistry":
        return [
            inline_requirement(
                "command",
                skill,
                f"command:ce#{occurrence}",
                occurrence_label(
                    r"use \ce for chemistry syntax",
                    occurrence,
                    source_commands(source).count(r"\ce"),
                ),
                command=r"\ce",
                minimum=1,
            )
            for occurrence in range(source_commands(source).count(r"\ce"))
        ]
    if slug == "advanced-physics.units":
        return [
            inline_requirement(
                "command",
                skill,
                f"command:pu#{occurrence}",
                occurrence_label(
                    r"use \pu for physical-unit syntax",
                    occurrence,
                    source_commands(source).count(r"\pu"),
                ),
                command=r"\pu",
                minimum=1,
            )
            for occurrence in range(source_commands(source).count(r"\pu"))
        ]
    return []


def source_objective_instruction(slug: str, source: str) -> str:
    if slug == "foundation.grouping":
        objective = "group the highlighted expression using {...}"
    elif slug == "foundation.delimiters":
        objective = r"use \left and \right for the scalable delimiters"
    elif slug == "intermediate.text-spacing":
        commands = [
            command
            for command in dict.fromkeys(source_commands(source))
            if command in TEXT_SPACING_COMMANDS
        ]
        objective = "use " + ", ".join(commands) + " exactly as named"
    elif slug in {"intermediate.matrices", "intermediate.cases", "intermediate.aligned"}:
        environments = list(dict.fromkeys(re.findall(r"\\begin\{([^}]+)\}", source)))
        objective = "use the " + " and ".join(environments) + " environment syntax"
    elif slug == "advanced-physics.chemistry":
        objective = r"use \ce for the chemistry source"
    elif slug == "advanced-physics.units":
        objective = r"use \pu for the physical-unit source"
    else:
        raise RuntimeError(f"no source-objective instruction for {slug}")
    return f"{objective}."


def prompt_contract(slug: str, source: str, skill: str, exercise_index: int) -> tuple[str, str | None]:
    if slug not in SOURCE_OBJECTIVE_FAMILIES:
        return ('{ kind = "visual_reconstruction" }', None)
    if exercise_index == EXACT_SOURCE_EXERCISE_INDEX:
        instruction = (
            "Exact-source transcription: reproduce the displayed canonical source exactly; "
            "every command and grouping mark is part of this drill."
        )
        return (
            "{ kind = \"exact_source\", instruction = " + q(instruction) + " }",
            "exact_source",
        )
    requirements = source_requirements(slug, source, skill)
    if not requirements:
        raise RuntimeError(f"{slug} source-objective formula has no requirement: {source}")
    instruction = source_objective_instruction(slug, source)
    return (
        "{ kind = \"syntax_objective\", instruction = "
        + q(instruction)
        + ", requirements = ["
        + ", ".join(requirements)
        + "] }",
        None,
    )


def skill_for(lesson_slug: str) -> str:
    if lesson_slug == "foundation.grouping":
        return "syntax.braces"
    if lesson_slug == "foundation.superscript":
        return "math.superscript"
    return f"skill.{lesson_slug}"


STANDARD_COMMANDS = r"""
^ _ {} \frac \dfrac \tfrac \binom \sqrt \sum \prod \coprod \lim \sup \inf \int \iint \iiint \oint
\left \right \middle \lfloor \rfloor \lceil \rceil \langle \rangle \lVert \rVert \vert \Vert
\leq \geq \neq \equiv \sim \simeq \cong \approx \propto \in \notin \ni \subset \supset \subseteq \supseteq
\to \mapsto \rightarrow \leftarrow \leftrightarrow \Rightarrow \Leftarrow \Leftrightarrow \Longrightarrow \longrightarrow
\xrightarrow \hookrightarrow \twoheadrightarrow \uparrow \downarrow \upharpoonright \rightharpoonup \leftharpoonup
\hat \widehat \bar \overline \underline \tilde \widetilde \dot \ddot \vec \overrightarrow \overbrace \underbrace \cancel \overset \underset
\mathrm \mathbf \mathit \mathbb \mathcal \mathfrak \mathsf \mathtt \boldsymbol \displaystyle \textstyle \text \operatorname
\, \; \! \quad \qquad \phantom \vphantom \hphantom \smash
\times \cdot \div \pm \mp \ast \star \circ \bullet \oplus \bigoplus \ominus \otimes \oslash \odot \wedge \vee \cup \setminus
\partial \nabla \Delta \Box \infty \hbar \ell \Re \Im \angle \perp \parallel
\forall \exists \nexists \neg \land \lor \implies \iff \vdash \dashv \models \top \bot
\ker \gcd \hom \arg \det \dim \exp \log \ln \sin \cos \tan \sinh \cosh \min \max \liminf \limsup \bmod \cdots \dagger
\alpha \beta \gamma \delta \epsilon \varepsilon \zeta \eta \theta \vartheta \iota \kappa \lambda \mu \nu \xi \pi \rho \sigma \tau \phi \varphi \chi \psi \omega
\Gamma \Delta \Theta \Lambda \Xi \Pi \Sigma \Upsilon \Phi \Psi \Omega
\begin \end \matrix \pmatrix \bmatrix \Bmatrix \vmatrix \Vmatrix \smallmatrix \array \cases \aligned \gathered
\tag \notag \nonumber \bra \ket \braket \ce \pu \AxiomC \UnaryInfC \BinaryInfC \dashedLine
""".split()


def substitute(source: str, index: int) -> str:
    variables = ["x", "y", "z", "u", "v", "q", "r"]
    first = variables[index % len(variables)]
    second = variables[(index + 2) % len(variables)]
    return (source.replace("@v@", first).replace("@w@", second).replace("@n@", str(index % 7 + 2)))


def exercise_source(formulas: list[str], exercise_index: int, seed: int) -> str:
    """Use every authored structure, then finish with seven mixed reviews."""
    if exercise_index < len(formulas):
        return substitute(formulas[exercise_index], seed)
    review_index = exercise_index - len(formulas)
    left = substitute(formulas[review_index], seed)
    right = substitute(formulas[(review_index + 5) % len(formulas)], seed + 17)
    return left + r"\qquad " + right


def tutorial_fragment(source: str) -> tuple[str, str]:
    """Select one load-bearing source fragment for guided completion."""
    for marker in ("^{", "_{"):
        start = source.find(marker)
        if start >= 0:
            depth = 0
            for index in range(start + 1, len(source)):
                if source[index] == "{":
                    depth += 1
                elif source[index] == "}":
                    depth -= 1
                    if depth == 0:
                        end = index + 1
                        return (f"span:{start}..{end}", source[start:end])
    start = source.find("\\")
    if start >= 0:
        end = start + 1
        while end < len(source) and source[end].isalpha():
            end += 1
        if end > start + 1:
            command = source[start:end]
            composite = command in ONE_ARGUMENT_COMMANDS or command in TWO_ARGUMENT_COMMANDS
            composite |= command in {
                r"\sqrt", r"\left", r"\begin", r"\overset", r"\underset",
                r"\braket", r"\tag", r"\pmod", r"\xrightarrow", r"\xleftarrow",
            }
            if not composite:
                return (f"span:{start}..{end}", command)
    return (f"span:0..{len(source)}", source)


ONE_ARGUMENT_COMMANDS = {
    r"\hat", r"\widehat", r"\bar", r"\overline", r"\tilde", r"\widetilde",
    r"\dot", r"\ddot", r"\vec", r"\overrightarrow", r"\underline", r"\cancel",
    r"\mathrm", r"\mathbf",
    r"\mathit", r"\mathbb", r"\mathcal", r"\mathfrak", r"\mathsf", r"\mathtt",
    r"\boldsymbol", r"\text", r"\operatorname", r"\phantom", r"\vphantom",
    r"\hphantom", r"\smash", r"\displaystyle", r"\textstyle", r"\bra", r"\ket",
    r"\ce", r"\pu",
}

TWO_ARGUMENT_COMMANDS = {
    r"\frac", r"\dfrac", r"\tfrac", r"\binom", r"\overset", r"\underset",
}

REFERENCE_EXAMPLES = {
    "^": r"x^{2}", "_": r"x_{i}", "{}": r"{x+y}",
    r"\frac": r"\frac{a}{b}", r"\dfrac": r"\dfrac{a}{b}",
    r"\tfrac": r"\tfrac{a}{b}", r"\binom": r"\binom{n}{k}",
    r"\sqrt": r"\sqrt[3]{x}", r"\left": r"\left(x\right)",
    r"\right": r"\left(x\right)", r"\middle": r"\left\langle x\middle|y\right\rangle",
    r"\xrightarrow": r"A\xrightarrow{f}B", r"\overbrace": r"\overbrace{x+y}^{sum}",
    r"\underbrace": r"\underbrace{x+y}_{sum}", r"\overset": r"\overset{!}{=}",
    r"\underset": r"\underset{x\in S}{\max}", r"\text": r"x\text{ for }x>0",
    r"\operatorname": r"\operatorname{rank}(A)", r"\bra": r"\bra{\psi}",
    r"\ket": r"\ket{\psi}", r"\braket": r"\braket{\phi|\psi}",
    r"\ce": r"\ce{2H2 + O2 -> 2H2O}", r"\pu": r"\pu{9.81 m//s2}",
    r"\begin": r"\begin{matrix}a&b\\c&d\end{matrix}",
    r"\end": r"\begin{matrix}a&b\\c&d\end{matrix}",
    r"\matrix": r"\begin{matrix}a&b\\c&d\end{matrix}",
    r"\pmatrix": r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
    r"\bmatrix": r"\begin{bmatrix}a&b\\c&d\end{bmatrix}",
    r"\Bmatrix": r"\begin{Bmatrix}a&b\\c&d\end{Bmatrix}",
    r"\vmatrix": r"\begin{vmatrix}a&b\\c&d\end{vmatrix}",
    r"\Vmatrix": r"\begin{Vmatrix}a&b\\c&d\end{Vmatrix}",
    r"\smallmatrix": r"\begin{smallmatrix}a&b\\c&d\end{smallmatrix}",
    r"\array": r"\begin{array}{cc}a&b\\c&d\end{array}",
    r"\cases": r"f(x)=\begin{cases}x,&x>0\\0,&x\leq0\end{cases}",
    r"\aligned": r"\begin{aligned}a&=b\\c&=d\end{aligned}",
    r"\gathered": r"\begin{gathered}a=b\\c=d\end{gathered}",
    r"\tag": r"\begin{aligned}a&=b\tag{1}\end{aligned}",
    r"\notag": r"\begin{aligned}a&=b\notag\end{aligned}",
    r"\nonumber": r"\begin{aligned}a&=b\nonumber\end{aligned}",
    r"\AxiomC": r"\begin{prooftree}\AxiomC{P}\UnaryInfC{Q}\end{prooftree}",
    r"\UnaryInfC": r"\begin{prooftree}\AxiomC{P}\UnaryInfC{Q}\end{prooftree}",
    r"\BinaryInfC": r"\begin{prooftree}\AxiomC{P}\AxiomC{Q}\BinaryInfC{R}\end{prooftree}",
    r"\dashedLine": r"\begin{prooftree}\AxiomC{P}\dashedLine\UnaryInfC{Q}\end{prooftree}",
}


def reference_example(canonical: str, fallback: str) -> str:
    if canonical in REFERENCE_EXAMPLES:
        return REFERENCE_EXAMPLES[canonical]
    if canonical in {r"\,", r"\;", r"\!", r"\quad", r"\qquad"}:
        return f"x{canonical} y"
    if canonical in ONE_ARGUMENT_COMMANDS:
        return f"{canonical}{{x}}"
    if canonical.startswith("\\"):
        return canonical
    return fallback


def reference_arguments(canonical: str) -> list[tuple[str, str]]:
    if canonical in TWO_ARGUMENT_COMMANDS:
        return [("first", "required_group"), ("second", "required_group")]
    if canonical == r"\sqrt":
        return [("index", "optional_group"), ("radicand", "required_group")]
    if canonical == r"\braket":
        return [("states", "required_group")]
    if canonical in ONE_ARGUMENT_COMMANDS:
        return [("argument", "required_group")]
    if canonical in {"^", "_"}:
        return [("script", "script_atom_or_group")]
    return []


def build_catalog() -> str:
    out = ["content_version = 2", "renderer_version = \"ratex-0.1.14\"", "font_version = \"ratex-katex-fonts-0.1.14\"", ""]
    out.extend(["[[skills]]", "id = \"math.symbols\"", "title = \"Mathematical Symbols\"", "description = \"Recognize literal letters, numerals, and common mathematical symbols.\"", "prerequisites = []", "evidence = \"visible_structure\"", ""])
    previous_by_track: dict[str, str] = {}
    all_exercises: list[tuple[str, str, list[str], bool]] = []
    for slug, track, title, description, capability, formulas, tags in LESSONS:
        prerequisite = previous_by_track.get(track) or TRACK_ENTRY_PREREQUISITE.get(track)
        prerequisites = [prerequisite] if prerequisite else []
        skill_id = skill_for(slug)
        if slug == "foundation.superscript":
            prerequisites.append("math.symbols")
        evidence = "source_objective" if slug in SOURCE_OBJECTIVE_FAMILIES else "visible_structure"
        out.extend(["[[skills]]", f"id = {q(skill_id)}", f"title = {q(title)}", f"description = {q(description)}", f"prerequisites = {array(prerequisites)}", f"evidence = {q(evidence)}", ""])
        previous_by_track[track] = skill_id

    for capability, status in CAPABILITIES:
        out.extend(["[[capabilities]]", f"id = {q(capability)}", f"status = {q(status)}", f"description = {q('Reviewed live tutor path for ' + capability.replace('.', ' ') + '.')}", ""])

    for lesson_index, (slug, track, title, description, capability, formulas, tags) in enumerate(LESSONS):
        skill_id = skill_for(slug)
        demonstration = (
            "x^{2}"
            if slug == "foundation.superscript"
            else substitute(formulas[0], lesson_index)
        )
        missing_selector, expected_fragment = tutorial_fragment(demonstration)
        notation_profile = "physics.quantum" if "quantum" in tags else "math.default"
        prerequisites = []
        if lesson_index > 0 and LESSONS[lesson_index - 1][1] == track:
            prerequisites = [skill_for(LESSONS[lesson_index - 1][0])]
        elif track in TRACK_ENTRY_PREREQUISITE:
            prerequisites = [TRACK_ENTRY_PREREQUISITE[track]]
        if slug == "foundation.superscript":
            prerequisites.append("math.symbols")
        out.extend([
            "[[lessons]]", f"id = {q(slug)}", "version = 2", f"track = {q(track)}",
            f"title = {q(title)}", f"description = {q(description)}",
            f"prerequisites = {array(prerequisites)}",
            f"introduces = {array([skill_id, 'math.symbols'] if slug == 'foundation.grouping' else [skill_id])}",
            "mastery_threshold = 0.80", f"challenge_id = {q('challenge.' + str(lesson_index % 20 + 1).zfill(2))}", "",
            "[[lessons.tutorial_steps]]", "kind = \"explain\"", f"command = {q(capability)}", f"text = {q(description)}", "",
            "[[lessons.tutorial_steps]]", "kind = \"demonstrate\"", f"latex = {q(demonstration)}", f"text = {q('Read the complete structure, then reproduce it from its source.')}", "",
            "[[lessons.tutorial_steps]]", "kind = \"complete_fragment\"", f"latex = {q(demonstration)}", f"missing_selector = {q(missing_selector)}", f"expected_fragment = {q(expected_fragment)}", "",
            "[[lessons.tutorial_steps]]", "kind = \"produce_with_hover\"", f"exercise_id = {q(slug + '.001')}", "",
            "[[lessons.tutorial_steps]]", "kind = \"produce_without_hover\"", f"exercise_id = {q(slug + '.002')}", "",
            "[[lessons.tutorial_steps]]", "kind = \"mix\"", f"exercise_ids = {array([slug + '.003', slug + '.004', slug + '.005'])}", "",
            "[[lessons.tutorial_steps]]", "kind = \"review_later\"", f"skill_ids = {array([skill_id])}", "",
        ])
        lesson_exercises = []
        for exercise_index in range(21):
            source = exercise_source(
                formulas,
                exercise_index,
                lesson_index * 23 + exercise_index,
            )
            exercise_id = f"{slug}.{exercise_index + 1:03d}"
            if exercise_id == "foundation.superscript.001":
                source = "x^{2}"
            contract, strictness = prompt_contract(slug, source, skill_id, exercise_index)
            exact_source = strictness == "exact_source"
            lesson_exercises.append(exercise_id)
            all_exercises.append((exercise_id, track, tags, not exact_source))
            alternatives = []
            if not exact_source and source.endswith("^{2}") and "{" in source:
                alternatives = [source[:-4] + "^2"]
            required_capabilities = [capability]
            if r"\begin{prooftree}" in source:
                required_capabilities.append("proof.tree")
            if exercise_id == "foundation.superscript.001":
                required_capabilities = [
                    "symbol.literal",
                    "syntax.group",
                    "scripts.superscript",
                ]
            out.extend([
                "[[lessons.exercises]]", f"id = {q(exercise_id)}", "version = 2",
                f"canonical_latex = {q(source)}", f"accepted_alternatives = {array(alternatives)}",
                f"skills = {array([skill_id, 'math.symbols'] if slug == 'foundation.grouping' else [skill_id])}",
                f"difficulty = {min(10, 1 + lesson_index // 4 + exercise_index // 8)}",
                f"target_time_ms = {7000 + min(lesson_index, 20) * 800 + (exercise_index % 5) * 1000}",
                f"explanation = {q(description)}", f"prompt_contract = {contract}",
                *(["strictness_override = \"exact_source\""] if exact_source else []),
                "allowed_modes = [\"tutorial\", \"learning\", \"focus\"]" if exact_source else "allowed_modes = [\"tutorial\", \"learning\", \"challenge\", \"endless\", \"focus\"]",
                f"tags = {array(tags)}", f"notation_profile = {q(notation_profile)}",
                f"required_capabilities = {array(required_capabilities)}", "render_surface = \"math_display\"", "",
            ])
            if exercise_id == "foundation.superscript.001":
                out.extend([
                    "[[lessons.exercises.node_hint_overrides]]", "selector = \"span:1..5\"",
                    "display_name = \"Superscript\"",
                    "explanation = \"A caret attaches this upper expression to x.\"",
                    "pedagogical_priority = 20", "",
                ])

    command_entries = []
    seen = set()
    for command in STANDARD_COMMANDS:
        if command not in seen:
            seen.add(command)
            command_entries.append((command, "command"))
    for slug, _, title, _, _, _, _ in LESSONS:
        command_entries.append((f"notation:{slug}", title))
    while len(command_entries) < 250:
        index = len(command_entries)
        lesson = LESSONS[index % len(LESSONS)]
        round_number = index // len(LESSONS) + 1
        command_entries.append(
            (
                f"notation:{lesson[0]}:pattern:{round_number}",
                f"{lesson[2]} pattern {round_number}",
            )
        )
    for index, (canonical, label) in enumerate(command_entries[:250]):
        lesson = LESSONS[index % len(LESSONS)]
        example = substitute(lesson[5][index % len(lesson[5])], index)
        if label == "command":
            label = canonical.removeprefix("\\") or "Grouping"
        if canonical == "^":
            label = "Superscript"
            example = "x^{2}"
        elif canonical == "_":
            label = "Subscript"
            example = "x_{i}"
        elif canonical == "{}":
            label = "Grouping"
            example = "{x+y}"
        category = "scripts" if canonical in {"^", "_"} else lesson[1]
        command_skill = {
            "^": "math.superscript",
            "_": "skill.foundation.subscript",
            "{}": "syntax.braces",
        }.get(canonical, skill_for(lesson[0]))
        example = reference_example(canonical, example)
        argument_lines = []
        for argument_name, argument_kind in reference_arguments(canonical):
            argument_lines.extend([
                "[[commands.arguments]]",
                f"name = {q(argument_name)}",
                f"kind = {q(argument_kind)}",
                "",
            ])
        reference_profile = (
            "physics.quantum"
            if "quantum" in lesson[6] or canonical in {r"\bra", r"\ket", r"\braket"}
            else None
        )
        out.extend([
            "[[commands]]", f"canonical = {q(canonical)}", "aliases = []",
            f"display_name = {q(label.replace('\\\\', '').replace('\\', '') or 'Grouping')}",
            f"category = {q(category)}", f"explanation = {q('Reference entry for ' + label + ' in the native tutor path.')}",
            f"skills = {array([command_skill])}", "capability_status = \"native\"",
            *([f"macro_profile = {q(reference_profile)}"] if reference_profile else []), "",
            *argument_lines,
            "[[commands.examples]]", f"source = {q(example)}", f"description = {q('A reviewed ' + category + ' example.')}", "",
        ])

    exercise_ids = [item[0] for item in all_exercises if item[3]]
    for challenge_index in range(20):
        sequence = [exercise_ids[(challenge_index * 31 + offset * 17) % len(exercise_ids)] for offset in range(12)]
        out.extend([
            "[[challenges]]", f"id = {q('challenge.' + str(challenge_index + 1).zfill(2))}", "version = 1",
            f"title = {q('Fluency Circuit ' + str(challenge_index + 1))}",
            f"description = {q('A fixed reviewed sequence spanning the current curriculum band.')}",
            f"exercise_ids = {array(sequence)}", "clean_best_time = true", "",
        ])

    pool_rules = [
        ("foundation", "Foundation", lambda item: item[1] == "foundation"),
        ("calculus", "Calculus", lambda item: "calculus" in item[2]),
        ("algebra-geometry", "Algebra and Geometry", lambda item: item[1] == "advanced-math"),
        ("quantum", "Quantum", lambda item: "quantum" in item[2] or "qft" in item[2]),
        ("relativity-fields", "Relativity and Fields", lambda item: "relativity" in item[2] or "classical-physics" in item[2]),
        ("general-advanced", "General Advanced", lambda item: item[1].startswith("advanced")),
    ]
    for pool_id, title, predicate in pool_rules:
        selected = [item[0] for item in all_exercises if item[3] and predicate(item)]
        out.extend([
            "[[pools]]", f"id = {q(pool_id)}", f"title = {q(title)}",
            f"description = {q('Deterministic mixed practice for ' + title.lower() + '.')}",
            f"exercise_ids = {array(selected)}", f"tags = {array([pool_id])}", "",
        ])
    return "\n".join(out)


def build_negative_controls() -> str:
    objective_pairs = [
        (
            "foundation.grouping",
            r"{x+z}",
            r"x+z",
            "explicit grouping is source evidence even when the math is equivalent",
        ),
        (
            "foundation.delimiters",
            r"\left(x+1\right)",
            r"(x+1)",
            "scalable delimiters require the named source commands",
        ),
        (
            "intermediate.text-spacing",
            r"x\quad y",
            r"x y",
            "the spacing objective requires the named source command",
        ),
        (
            "intermediate.matrices",
            r"\begin{pmatrix}x&y\\1&2\end{pmatrix}",
            r"\begin{matrix}x&y\\1&2\end{matrix}",
            "the matrix objective requires the named environment",
        ),
        (
            "intermediate.cases",
            r"f(x)=\begin{cases}x,&x>0\\0,&x\leq0\end{cases}",
            r"f(x)=\left\{\begin{array}{ll}x,&x>0\\0,&x\leq0\end{array}\right.",
            "the cases objective requires the cases environment",
        ),
        (
            "intermediate.aligned",
            r"\begin{aligned}x+y&=2\\x-y&=0\end{aligned}",
            r"\begin{array}{rcl}x+y&=&2\\x-y&=&0\end{array}",
            "the alignment objective requires the aligned environment",
        ),
        (
            "advanced-physics.chemistry",
            r"\ce{2H2 + O2 -> 2H2O}",
            r"2H_2+O_2\to2H_2O",
            "chemistry source evidence requires the chemistry command",
        ),
        (
            "advanced-physics.units",
            r"\pu{9.81 m//s2}",
            r"9.81\,\mathrm{m}/\mathrm{s}^{2}",
            "unit source evidence requires the physical-unit command",
        ),
    ]
    pairs = [
        (
            canonical,
            rejected,
            reason,
            family,
            source_requirements(family, canonical, skill_for(family)),
        )
        for family, canonical, rejected, reason in objective_pairs
    ] + [
        (r"x^{2}", r"x_{2}", "superscript is not a subscript", "core-structural", []),
        (r"\frac{x}{y}", r"\frac{y}{x}", "fraction arguments are ordered", "core-structural", []),
        (r"x\cdot y", r"x\times y", "multiplication glyphs are not implicit aliases", "core-structural", []),
        (r"\sum_{i=1}^{n}i", r"\prod_{i=1}^{n}i", "sum is not product", "core-structural", []),
        (r"x\leq y", r"x\geq y", "relation direction matters", "core-structural", []),
        (r"\sqrt{x}", r"x^{2}", "root is not power", "core-structural", []),
        (r"\int_0^1 x\,dx", r"\int_1^0 x\,dx", "integral bounds are ordered", "core-structural", []),
        (r"A\subseteq B", r"B\subseteq A", "set inclusion direction matters", "core-structural", []),
        (r"[x,p]=i\hbar", r"\{x,p\}=i\hbar", "commutator is not anticommutator", "core-structural", []),
        (r"T^{\mu}{}_{\nu}", r"T_{\mu}{}^{\nu}", "tensor index variance matters", "core-structural", []),
    ]
    for lesson_index, lesson in enumerate(LESSONS):
        for pair_index in range(3):
            pairs.append(
                (
                    lesson[5][pair_index],
                    lesson[5][pair_index + 5],
                    f"{lesson[0]} uses a different authored structure",
                    lesson[0],
                    [],
                )
            )
    out = ["format_version = 1", ""]
    for index, (canonical, rejected, reason, family, requirements) in enumerate(pairs[:100]):
        canonical = substitute(canonical, index + 41)
        rejected = substitute(rejected, index + 41)
        out.extend([
            "[[controls]]", f"id = {q('negative.' + str(index + 1).zfill(3))}",
            f"family = {q(family)}",
            f"canonical = {q(canonical)}",
            f"rejected = {q(rejected)}", f"reason = {q(reason)}",
            *(["source_requirements = [" + ", ".join(requirements) + "]"] if requirements else []),
            "strictness = \"learning\"", "",
        ])
    return "\n".join(out)


def build_corpus() -> str:
    out = ["format_version = 1", "renderer_version = \"ratex-0.1.14\"", "font_version = \"ratex-katex-fonts-0.1.14\"", ""]
    reviewed = [
        (lesson, formula)
        for lesson in LESSONS
        for formula in lesson[5]
    ]
    if len(reviewed) < 500:
        raise RuntimeError("renderer corpus requires at least 500 explicit authored formulas")
    for index, (lesson, formula) in enumerate(reviewed[:500]):
        source = substitute(formula, index + 101)
        out.extend([
            "[[formulas]]", f"id = {q('corpus.' + str(index + 1).zfill(3))}",
            f"family = {q(lesson[0])}", f"source = {q(source)}", "reviewed = true",
            *([f"profile = {q('physics.quantum')}"] if "quantum" in lesson[6] else []),
            f"expected_capability = {q(lesson[4])}", "mapping_required = true", "",
        ])
    return "\n".join(out)


def generated_assets() -> dict[Path, str]:
    """Return every deterministic generated asset and its expected contents."""
    return {
        GENERATED / "catalog.toml": build_catalog(),
        TESTS / "negative_controls.toml": build_negative_controls(),
        CORPUS / "renderer.toml": build_corpus(),
    }


def digest(source: str) -> str:
    return hashlib.sha256(source.encode("utf-8")).hexdigest()[:12]


def check_assets(assets: dict[Path, str]) -> bool:
    clean = True
    for path, expected in assets.items():
        if not path.is_file():
            print(f"generated asset is missing: {path.relative_to(ROOT)}", file=sys.stderr)
            clean = False
            continue
        actual = path.read_text(encoding="utf-8")
        if actual != expected:
            print(
                f"generated asset is stale: {path.relative_to(ROOT)} "
                f"(checked in {digest(actual)}, expected {digest(expected)})",
                file=sys.stderr,
            )
            clean = False
    if not clean:
        print(
            "run `python3 tools/generate_builtin_content.py` and review the resulting diff",
            file=sys.stderr,
        )
    return clean


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="generate deterministic built-in TeXterity content"
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail when checked-in generated assets differ without modifying them",
    )
    return parser.parse_args()


def main() -> int:
    arguments = parse_args()
    assets = generated_assets()
    if arguments.check:
        if check_assets(assets):
            print(f"generated content is current ({len(assets)} assets)")
            return 0
        return 1

    GENERATED.mkdir(parents=True, exist_ok=True)
    CORPUS.mkdir(parents=True, exist_ok=True)
    TESTS.mkdir(parents=True, exist_ok=True)
    for path, source in assets.items():
        path.write_text(source, encoding="utf-8")
    print(f"wrote {len(assets)} deterministic content assets")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
