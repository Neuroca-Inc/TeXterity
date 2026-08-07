# Advanced Mathematics and Physics Coverage Matrix

This matrix is normative for desktop v1.0. “Supported” means the complete tutor path works: parsing, rendering, source spans, hover regions, guide extraction, grading, diagnostics, and corpus tests.

Capability statuses:

- `native`: RaTeX parses and renders the construct directly.
- `macro-expanded`: a bounded, versioned tutor macro expands to native constructs.
- `tectonic-validation-only`: allowed only in the later document track, never in built-in live math lessons.
- `unsupported`: rejected by content validation.

## A. Core TeX and AMS-style mathematics

| Family | Required examples | Required status |
|---|---|---|
| Grouping and scripts | `{}`, `^`, `_`, nested scripts, prescripts through safe macros | native / macro-expanded |
| Fractions and roots | `\frac`, `\dfrac`, `\tfrac`, `\binom`, `\sqrt[n]{}` | native |
| Operators and limits | `\sum`, `\prod`, `\coprod`, `\lim`, `\sup`, `\inf`, `\int`, `\iint`, `\iiint`, `\oint` | native or tested macro |
| Delimiters | `\left`, `\right`, `\middle`, floor, ceiling, angle, norm, vertical bars | native |
| Relations and arrows | ordinary and negated relations, long arrows, harpoons, maps-to, extensible arrows | native / macro-expanded |
| Accents and annotations | hats, bars, tildes, dots, vectors, over/underbrace, overset, underset, cancelation | native / macro-expanded |
| Math alphabets | roman, italic, bold, blackboard, calligraphic, fraktur, sans, monospace | native |
| Text and spacing | `\text`, operator names, thin/medium/thick/negative spaces, quads | native |
| Styles and invisibles | display/text/script styles, phantom, vphantom, hphantom, smash, lap constructs where available | native / macro-expanded |

## B. Multiline and structured mathematics

| Family | Required examples | Required status |
|---|---|---|
| Matrices | matrix, pmatrix, bmatrix, Bmatrix, vmatrix, Vmatrix, smallmatrix | native |
| Arrays and cases | `array`, column alignment, `cases`, piecewise functions | native |
| Equation layouts | equation, aligned, align, alignat, gathered, gather, split | native |
| Numbering controls | `\tag`, `\tag*`, `\notag`, `\nonumber` | native |
| Proof notation | inference trees and sequent-calculus proof trees | native |

## C. Analysis and applied mathematics

Required curriculum families:

- limits and asymptotics;
- ordinary, partial, material, covariant, and functional derivatives;
- Jacobians, Hessians, gradients, divergence, curl, Laplacians, d'Alembertians;
- line, surface, volume, contour, and path integrals;
- sequences, series, products, continued fractions;
- Fourier, Laplace, Mellin, Z, and other transform notation;
- distributions, delta functions, principal values, weak derivatives;
- probability, expectation, variance, covariance, conditional notation;
- special functions, orthogonal polynomials, Gamma/Beta/zeta notation;
- optimization, argmin/argmax, constrained extrema;
- differential equations and boundary/initial conditions.

Status: native primitives plus bounded macros for conventional derivative/operator spellings.

## D. Algebra, geometry, topology, and logic

Required curriculum families:

- sets, maps, equivalence relations, quotient structures;
- groups, rings, fields, modules, algebras, categories, functors, natural transformations;
- exact sequences and diagram-like arrow compositions expressible in math mode;
- logical connectives, quantifiers, turnstiles, entailment, model notation;
- number-theory congruences, valuations, divisibility, Legendre/Jacobi symbols;
- manifolds, charts, tangent/cotangent spaces, bundles, connections;
- differential forms, wedge products, pullbacks, pushforwards, Lie derivatives;
- homology, cohomology, fundamental groups, chain complexes;
- norms, inner products, dual pairings, Banach/Hilbert space notation.

Status: native symbols/environments plus tested macros for conventional semantic wrappers.

## E. Tensor calculus and relativity

Required examples include:

```latex
T^{\mu}{}_{\nu},\qquad
\nabla_{\mu} T^{\mu\nu}=0,\qquad
R^{\rho}{}_{\sigma\mu\nu},\qquad
G_{\mu\nu}+\Lambda g_{\mu\nu}=8\pi G T_{\mu\nu}
```

Coverage requirements:

- dense upper/lower indices and empty grouping for index placement;
- contractions and symmetrization/antisymmetrization notation;
- Christoffel symbols, curvature tensors, tetrads, spin connections;
- metric, line element, proper time, covariant derivatives;
- differential forms and Hodge duals;
- ADM, cosmology, and relativistic fluid notation.

Status: native scripts and symbols, macro-expanded semantic conveniences.

## F. Quantum mechanics and quantum field theory

Required examples include:

```latex
\langle \psi | \hat{H} | \psi \rangle,
\qquad [\hat{x},\hat{p}]=i\hbar,
\qquad
\mathcal{Z}=\int \mathcal{D}\phi\,e^{iS[\phi]/\hbar}
```

Coverage requirements:

- bras, kets, inner products, outer products;
- commutators, anticommutators, expectation values;
- operator accents, density matrices, traces, tensor products;
- time ordering, normal ordering, creation/annihilation operators;
- Lagrangian/Hamiltonian densities, actions, functional integrals;
- gamma matrices, spinors, indexed fields, propagators;
- gauge, group-representation, and symmetry notation.

Status: native primitives with bounded `braket`/physics-style macro profiles.

## G. Classical, continuum, and statistical physics

Required curriculum families:

- analytical mechanics and variational calculus;
- electromagnetism and Maxwell systems;
- waves, optics, and dispersion relations;
- thermodynamics and statistical ensembles;
- fluid mechanics, continuum mechanics, stress and strain tensors;
- plasma physics and magnetohydrodynamics;
- astrophysics, orbital mechanics, and radiative transfer;
- dimensional analysis and scientific constants.

Status: native mathematical notation plus safe domain macros.

## H. Chemistry and scientific units

| Family | Examples | Required status |
|---|---|---|
| Chemistry | `\ce{Fe^{2+} + 2e- -> Fe}`, equilibrium arrows, isotopes, reaction annotations | native RaTeX `mhchem` support |
| Physical units | `\pu{1.5e-3 mol//L}`, values, products, quotients, exponents | native RaTeX `\pu` support |
| SI aliases | curriculum macros such as `\qty`, `\unit`, `\SI` where safely reducible | macro-expanded |

## I. Explicit exclusions from live math v1

The following are not implied by advanced math coverage:

- arbitrary package loading;
- TikZ, PGFPlots, PSTricks, Asymptote, or general graphics programming;
- unrestricted `\newcommand`, assignments, counters, file I/O, shell escape, or conditionals;
- arbitrary document classes and page-layout packages in the live prompt renderer;
- packages requiring external programs;
- any construct that cannot produce stable source-linked hover regions.

These may be considered for a controlled document track through Tectonic, but they are not silently accepted in live exercises.

## J. Release gate

For every row above, the repository shall contain:

1. parser fixtures;
2. renderer golden fixtures;
3. hover-region overlay fixtures;
4. accepted-answer and negative-control tests;
5. at least one curriculum exercise;
6. a capability-registry entry;
7. a documented status and fallback policy.