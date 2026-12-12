# Changelog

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


## 2026-12-10 23:00 — Механика повторяющихся действий: рост DC и наказания за провалы

**Request:** Если игрок повторяет одно и то же действие, сложность растёт с каждым разом, а за каждый не успех ИИ мастер наказывает игрока (hp, gold, предметы, репутация), но не ломает суть повествования
**Changes:**
- src/domain/history.rs: добавлен метод `count_repeated_action()` для подсчёта подряд идущих одинаковых действий игрока
- src/ai/master.rs: добавлено поле `repeated_count` в `TurnContext`
- src/ai/prompt.rs: 
  - Добавлен блок **ПОВТОРНЫЕ ДЕЙСТВИЯ И НАКАЗАНИЯ ЗА ПРОВАЛЫ** в `SYSTEM_TEMPLATE`
  - Добавлено поле `__REPEATED_COUNT__` в `TURN_TEMPLATE` и `FAILURE_TEMPLATE`
  - Инструкции для наказаний через state_patch (hp_delta, gold_delta, remove_items, memory_add, npc_update, add_npcs)
  - Обновлена `turn_prompt` для подстановки `repeated_count`
- src/app/app.rs: в `snapshot` подсчёт повторов через `history().count_repeated_action()`
- src/app/session.rs, examples/ai_smoke.rs: добавлено поле `repeated_count: 0` в тестовые инициализаторы
**Status:** done

## 2026-12-13 15:30 — Исправление языка контента, XpService, IntentParser

**Request:** Исправить жёстко заданный язык контента (Lang::Ru), вынести начисление XP в единый сервис, добавить модуль сервисов
**Changes:**
- src/domain/state.rs: добавлено поле `content_lang: Lang` в `GameState` с дефолтом Ru, геттер/сеттер
- src/app/app.rs: `snapshot()` теперь использует `state.content_lang()` вместо жёсткого `Lang::Ru`
- src/app/app.rs: добавлено `pending_content_lang` для передачи языка при генерации мира
- src/app/panels/new_game.rs: `WorldRequest` уже включал `content_lang`, теперь он сохраняется в состоянии
- src/app/services.rs (новый): `XpService` — единая точка начисления XP (check success, combat victory, level up)
- src/app/mod.rs: добавлен модуль `services` и реэкспорт `XpService`
- src/app/panels/new_game.rs: исправлено clippy предупреждение `erasing_op` (убрано `5 * 0`)
**Status:** done

## 2026-12-13 16:45 — Исправление парсинга целей квестов: поддержка строкового формата

**Request:** При генерации мира ИИ возвращал цели квестов как строки вместо объектов, что вызывало ошибку парсинга JSON
**Changes:**
- src/ai/protocol.rs: добавлен `RawObjectiveSpec` с `serde(untagged)` для принятия и строк, и объектов
- src/ai/protocol.rs: кастомный десериализатор `deserialize_objectives` преобразует строки в `ObjectiveSpec{text, target: 1}`
- src/ai/protocol.rs: добавлены тесты `quest_objectives_accept_string_format` и `quest_objectives_accept_mixed_format`
**Status:** done