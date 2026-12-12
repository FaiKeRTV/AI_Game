# Changelog

## 2026-12-10 19:30 — Изучение проекта

**Request:** Изучить структуру и состояние проекта AI_Game
**Changes:**
- Прочитаны основные модули: domain, ai, app, rules, persistence
- Запущены все тесты (302 passed)
- Проверен clippy (12 предупреждений) и форматирование (есть отличия)
**Status:** no changes needed

## 2026-12-10 20:15 — Добавлено строгое правило жанра для Мастера

**Request:** Добавить строгое правило для Мастера, чтобы он соблюдал жанр, выбранный игроком при создании кампании (фэнтези, киберпанк, пост-апокалипсис и т.д.)
**Changes:**
- src/domain/state.rs: добавлено поле `genre` в `GameState` с геттером и сеттером
- src/ai/master.rs: добавлено поле `genre` в `TurnContext`; обновлены вызовы `system_prompt` в `OpenAiMaster`
- src/ai/prompt.rs: добавлен блок **ЖАНР КАМПАНИИ** в `SYSTEM_TEMPLATE` с запретом смешивания сеттингов; `system_prompt` теперь принимает и подставляет жанр
- src/app/app.rs: добавлено `pending_genre` в `AiGameApp`; жанр сохраняется при генерации мира и передаётся в `state_from_draft`; обновлён `snapshot` для передачи жанра в `TurnContext`; демо-кампания использует "классическое фэнтези"
- src/app/session.rs: тестовый хелпер `context` теперь включает жанр
- examples/ai_smoke.rs: пример обновлён для передачи жанра в `TurnContext`
**Status:** done

## 2026-12-10 22:15 — Исправлено начисление XP в бою

**Request:** В бою за успешные действия XP не давали — нужно начислять 10 XP за каждую успешную проверку игрока в бою
**Changes:**
- src/app/app.rs: в `sync_combat_log` добавлено подсчёт успешных проверок игрока (CombatEvent::Check с grade.is_success()) и начисление 10 XP за каждую; клонирование событий для избежания конфликта заимствований
**Status:** done

## 2026-12-10 21:30 — Переработана система действий: XP за успехи, критический успех для невозможных действий

**Request:** Переработать систему действий: каждое успешное действие даёт 10 опыта, сложность действия спрашивается у ИИ мастера, невозможные действия (воскрешение, убийство сильнеего врага незаметно) возможны только при критическом успехе
**Changes:**
- src/ai/master.rs: добавлено поле `requires_crit` в `DiceRequest` для пометки невозможных действий
- src/ai/protocol.rs: добавлено поле `requires_crit` в `RawDiceRequest` для парсинга ответа Мастера
- src/ai/prompt.rs: обновлена JSON-схема и правила в `SYSTEM_TEMPLATE` с инструкцией использовать `requires_crit: true` для невозможных действий
- src/domain/combat/check.rs: добавлено поле `requires_crit` в `CheckSpec`; метод `with_requires_crit`
- src/rules/combat/resolve.rs: обновлена `grade_for` для проверки `requires_crit` — обычный успех считается провалом если требуется крит
- src/rules/combat/modifiers.rs: автоматическое определение `requires_crit` в бою для убийства гораздо сильнеего врага незаметно (разница уровней 5+) и использования сил воскрешения
- src/domain/combat/action.rs: добавлено поле `requires_crit` в `ActionProposal` с дефолтом `false`
- src/rules/combat/parse.rs: инициализация `requires_crit: false` во всех конструкторах `ActionProposal`
- src/app/app.rs: в `roll_dice` проверка `requires_crit` — успех только при крите; начисление 10 XP за каждую успешную проверку (не только в бою)
- examples/ai_smoke.rs: обновлён тестовый `DiceRequest` с `requires_crit: false`
**Status:** done
