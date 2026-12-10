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
