# TeXterity User Guide

TeXterity asks you to type the LaTeX source for a rendered mathematical
expression. Everything happens locally on your computer.

## Navigate and choose a lesson

The logo in the upper-left returns Home. The left rail provides **Learn**,
**Practice**, **Progress**, **Reference**, **Achievements**, and **Settings**.
Collapse it when you want more workbench space; TeXterity remembers that choice.
On a narrow window the rail collapses automatically and opens as a temporary
drawer without overwriting your saved preference.

Home's primary action is **Choose a lesson**. Learn lists tracks in authored
order, beginning with Foundation. Available lessons expose **Start Tutorial**
and **Practice** directly. Expand **Lesson details** for coverage and mastery
information. Locked lessons remain visible and name their required skills; the
interface does not bypass their real mastery gates.

A tutorial is one continuous journey:

1. Read the lesson brief, which presents the authored explanation and
   demonstration together.
2. Select **Try it**, then restore the required missing source fragment.
3. Complete the production prompts in the same formula-first workbench.

No tutorial content or completion gate is skipped. Practice starts the same
lesson's production exercises without the tutorial prelude, as before.

## Practice formats

- **Tutorial** introduces one construct at a time and permits stepwise hints or
  an explicit Fill Answer action.
- **Learning** allows repeated submissions, exact source-fragment hints, and a
  whole-expression guide without time pressure.
- **Challenge** uses a fixed sequence and records a clean best time only when no
  hint was used.
- **Endless** draws a deterministic, non-repeating mixed sequence. Practice
  permits hints; Clean does not.
- **Focus Practice** creates a short repair session from weak or overdue skills
  and explains the selection. A fresh profile receives a balanced starter set
  instead of a claim about learning history that does not yet exist.

The Practice destination lists Challenge sets immediately, offers Practice and
Clean Endless variants with their curated pools, and explains the current Focus
recommendation before starting it.

## The session workbench

Every mode uses the same stable vertical workspace: compact session header,
large centered formula, source inspector, fixed-height feedback, and multiline
editor beneath the formula. Feedback changes in place and does not push the
editor or primary action down the page.

Most prompts are **Visual reconstruction**: write any accepted LaTeX that expresses
the visible structure. When a lesson teaches syntax that the rendering cannot reveal,
the workbench instead shows a **Source objective** with the required construct and
its location. Amber outlines or gap markers are teaching overlays, not characters in
the rendered mathematics. An **Exact-source drill** is always labeled explicitly and
shows the canonical source specimen above the editor; exact spelling is never hidden
behind an ordinary visual prompt.

Click or keyboard-focus the formula to inspect it. Hovering a region, or moving
between focused regions with the keyboard, fills the inspector with its exact
canonical source and explanation. Hold `Shift` while pointing to select the
nearest enclosing construct. Formula ink follows the active theme, including
both high-contrast modes; authored non-default formula colors remain authored.

There is one **Hint** control in the header. Its drawer contains the whole-source
guide, copy action, Tutorial Fill Answer, and Challenge assistance opt-in when
those actions are permitted. Enabling Challenge assistance does not itself alter
a clean run, but using a source-revealing hint marks that run assisted. Session
pause, finish-Endless, and leave actions live under **Session options** rather
than occupying the workbench permanently.

The editor displays at least three rows, uses IBM Plex Mono, shows line numbers,
and highlights LaTeX commands, grouping, scripts, and the localized diagnostic
span. It receives focus once for each new prompt; it does not trap `Tab` or steal
focus again on every frame.

## Session keyboard controls

| Key | Action |
|---|---|
| `Enter` | Insert a newline in the source editor |
| `Ctrl+Enter` | Check the answer or required tutorial fragment |
| `Ctrl+Shift+Enter` | Check and continue immediately when correct |
| `Escape` | Close an open Hint/options panel; otherwise pause or resume |
| `Ctrl+H` | Open and toggle the whole-expression guide when permitted |
| `Alt+Left` / `Alt+Right` | Move through regions while the formula is focused |
| `F1` | Open the reference for the focused formula construct |
| `Tab` / `Shift+Tab` | Move through ordinary controls |

After feedback appears, either check shortcut continues exactly once. Shortcut
events are consumed so one key press cannot activate multiple controls.
Settings accepts safe custom chords, normalizes their spelling, and blocks
duplicates, unmodified typing keys, `Tab`, and standard editor commands. The
old `Enter` / `Ctrl+Enter` default pair migrates automatically; unrelated valid
custom bindings are preserved.

## Results, progress, and reference

Learning and Tutorial results emphasize skill movement, incomplete stability
gates, recommended lessons, and **Next lesson**. Scored modes also show score,
active response time, response distribution, clean/assisted status, and records.
Repeat, Focus practice, and return-to-lessons actions reuse the completed
session's real mode and catalog data.

Progress is divided into **Overview**, **Skills**, **History**, **Records**, and
**Data**. Reference uses searchable list/detail navigation with a native rendered
example. Achievements state their human-readable requirement and current status.

Progress, settings, achievements, and challenge records are stored in a local
SQLite database. The Progress screen can export a portable JSON profile and
import it transactionally. Exports do not contain raw answers or a machine
identifier. Reset actions always name their scope and require confirmation.

If a database is corrupt, TeXterity preserves it with a `.corrupt-*` suffix,
creates a fresh database, and reports both the preserved path and the next
action.

## Accessibility and diagnostics

New profiles begin in Dark. Settings retains Dark, Light, and System choices;
High contrast works with the resolved dark or light theme. Independent UI and
formula scaling cover 100–200% interface scale and 75–250% formula scale.
Reduced motion removes UI and scroll animation. Focus rings, accessible names
for icon-only controls, keyboard-reachable formula regions, and modal focus
containment support pointer-free use.

IBM Plex Sans, IBM Plex Mono, Lucide icons, and the TeXterity logo are bundled
and loaded locally, so typography, icons, and logo rendering do not depend on
host fonts or a network. Settings edits remain a local draft until **Apply**;
**Cancel** restores the saved values. Optional correct/incorrect sound cues have
independent mute and volume. Sound is off by default, opens the system audio
device only when first used, and never blocks a lesson if audio is unavailable.

The diagnostics export contains app, platform, content, and pinned-renderer
versions plus a bounded list of recent errors. Aggregate progress counts are
included only after selecting the explicit opt-in checkbox. Raw answers and
machine identifiers are never included.
