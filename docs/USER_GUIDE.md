# TeXterity User Guide

TeXterity asks you to type the LaTeX source for a rendered mathematical
expression. Everything happens locally on your computer.

## Choosing a mode

- **Tutorial** introduces one construct at a time and permits stepwise hints or
  an explicit Fill Answer action.
- **Learning** allows repeated submissions, exact source-fragment hints, and a
  whole-expression guide without time pressure.
- **Challenge** uses a fixed sequence and records a clean best time only when no
  hint was used.
- **Endless** draws a deterministic, non-repeating mixed sequence. Practice
  permits hints; Clean does not.
- **Focus Practice** creates a short repair session from weak or overdue skills
  and explains the selection.

## Session keyboard controls

| Key | Action |
|---|---|
| `Enter` | Submit the answer |
| `Ctrl+Enter` | Submit and advance immediately when correct |
| `Escape` | Pause or open the leave confirmation |
| `Ctrl+H` | Toggle the whole-expression guide when permitted |
| `Alt+Left` / `Alt+Right` | Move through formula regions |
| `F1` | Open the command reference for the focused construct |
| `Tab` / `Shift+Tab` | Move through ordinary controls |

Hovering or keyboard-focusing a formula region reveals its exact canonical
source. Hold `Shift` to select the nearest enclosing construct. Challenge and
Clean Endless sessions keep these hints disabled unless you deliberately mark
the run assisted.

## Progress and privacy

Progress, settings, achievements, and challenge records are stored in a local
SQLite database. The Progress screen can export a portable JSON profile and
import it transactionally. Exports do not contain raw answers or a machine
identifier. Reset actions always name their scope and require confirmation.

If a database is corrupt, TeXterity preserves it with a `.corrupt-*` suffix,
creates a fresh database, and reports both the preserved path and the next
action.
