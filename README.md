# DND AI Game

A text-based D&D 5e-inspired game with an AI Dungeon Master, built in Rust with egui/eframe.

## Features

- **AI Dungeon Master** — LLM-powered narrative generation via local (Ollama/LM Studio) or cloud (OpenAI) backends
- **Grid-based Combat** — 16×12 tactical grid with initiative, actions, movement, and BFS pathfinding
- **Character System** — 6 abilities, skills, HP/AC, equipment, inventory, currency (CP/SP/GP/PP)
- **Procedural World** — Hex-crawl exploration, settlements, NPCs, quests, factions
- **Holdings & Domain Play** — Manage strongholds, populations, projects, vassals
- **Journal & Diary** — Auto-generated session logs, quest tracking, NPC notes
- **State Machine Architecture** — Deterministic state patches with validation
- **Offline-First** — Works without internet when using local LLM

## Architecture

| Phase | Status | Description |
|-------|--------|-------------|
| 0 | ✅ | Skeleton: eframe app, state patches, logging, settings |
| 1 | ✅ | Domain Core: Entity-Component, Time, RNG, Dice, Items |
| 2 | ✅ | Character: Abilities, Skills, Classes, Inventory, Level-up |
| 3 | ✅ | World Map: Hex grid, POI, Biomes, Settlements, Travel |
| 4 | ✅ | AI Integration: LLM abstraction, Prompt Builder, Function Calling |
| 5 | 🔄 | Combat Engine: Grid, Initiative, Actions, BFS, AI Tactics |
| 6 | ⏳ | Adventure Loop: Encounters, Rest, Rewards, Downtime |
| 7 | ⏳ | Journal: Quests, NPCs, Diary, Calendar |
| 8 | ⏳ | Holdings: Strongholds, Projects, Vassals, Simulation |

## Quick Start

### Prerequisites

- Rust 1.78+ (`rustup default stable`)
- For local LLM: [Ollama](https://ollama.ai) or [LM Studio](https://lmstudio.ai)

### Run

```bash
# Clone
git clone https://github.com/FaiKeRTV/AI_Game.git
cd AI_Game

# Run (debug)
cargo run

# Run (release - faster)
cargo run --release
```

### LLM Setup

1. **Local (recommended)**: Install Ollama, pull a model:
   ```bash
   ollama pull llama3.1:8b
   ollama serve
   ```
   In-game: Settings → Provider: "Ollama", Model: "llama3.1:8b"

2. **Cloud**: Settings → Provider: "OpenAI", enter API key

## Controls

| Key | Action |
|-----|--------|
| `Tab` | Toggle UI panels |
| `Enter` | Submit action in chat |
| `Esc` | Close modals / Cancel |
| `Space` | Pause/Resume (in travel/combat) |
| `1-9` | Quick action slots |

## Project Structure

```
src/
├── ai/              # LLM client, prompt builder, function calling
├── app/             # eframe app, UI panels, state management
├── domain/          # Core domain models (Character, World, Combat, etc.)
├── export/          # Save/Load, JSON export
├── i18n/            # Localization (RU/EN)
├── persistence/     # File-based saves, settings
├── rules/           # D&D 5e mechanics (dice, combat, travel)
└── lib.rs / main.rs
```

## Development

### Code Quality

```bash
# Format
cargo fmt

# Lint
cargo clippy --all-targets --all-features -- -D warnings

# Test
cargo test

# Coverage (install: cargo install cargo-llvm-cov)
cargo llvm-cov --html
```

### Skills (AI-assisted development)

This project uses [skills](https://skills.sh) for consistent engineering practices:

- **Rust**: `rust-best-practices`, `rust-review`, `rust-async-patterns`, `rust-testing`, `rust-patterns`, `m06-error-handling`, `m15-anti-pattern`
- **Engineering**: `tdd`, `code-review`, `diagnosing-bugs`, `grill-with-docs`, `to-spec`, `to-tickets`, `implement`, `improve-codebase-architecture`, `domain-modeling`, `codebase-design`

Install: `npx skills@latest add mattpocock/skills -a cursor` + Rust skills

## License

MIT License — see [LICENSE](LICENSE) for details.

## Credits

- [egui](https://github.com/emilk/egui) — Immediate mode GUI
- [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) — Native app framework
- [tokio](https://tokio.rs) — Async runtime
- [Ollama](https://ollama.ai) — Local LLM inference
- Inspired by D&D 5e SRD and solo RPG systems

---

*Phase 0-4 complete. Currently implementing Phase 5: Combat Engine.*