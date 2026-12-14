# Changelog

## 2026-12-14 12:00 — Исправление путей к музыме, конфигам и сохранениям (переносимый режим)

**Request:** Исправить ошибку с музыкой — файлы музыки, настройки ИИ и сохранения должны храниться рядом с EXE-файлом, а не в AppData\Roaming

**Changes:**
- src/persistence/paths.rs: переписан `AppPaths::discover()` — теперь использует папку с исполняемым файлом как базовую (переносимый режим); добавлен `music_dir()` и `base_dir()`; фолбэк на системную папку данных и текущую директорию
- src/app/app.rs: инициализация музыки теперь использует `paths.music_dir()` вместо хакерского `paths.saves_dir().parent()...join("Music")`
- Добавлены тесты для `music_dir()` и проверки, что она находится под базовой директорией

**Status:** done

## 2026-12-14 11:45 — Удаление демо-кампании из игры

**Request:** Убрать демо-кампанию и все связанные с ней упоминания из игры

**Changes:**
- src/app/mod.rs: удалён модуль `demo`
- src/app/demo.rs: удалён файл с реализацией демо-кампании
- src/app/app.rs: 
  - удалён импорт `crate::app::demo`
  - заменена инициализация демо-состояния на пустое состояние с дефолтным героем
  - удалена функция `start_demo()` и её вызов в главном меню
  - удалена функция `demo_start()` и все тесты, использующие `demo::demo_state()` — заменены на новый `test_state()` с тестовым фактом
- src/app/panels/main_menu.rs: удалён вариант `NewGameDemo` из `MainMenuAction`, удалена кнопка «Демо-кампания» в wizard создания
- src/app/panels/new_game.rs: удалён вариант `Demo` из `NewGameAction`, удалена кнопка «Демо-кампания»
- src/i18n/keys.rs: удалён ключ `NewGameDemo` из enum `Key` и массива `ALL` (размер 215 → 214)
- src/i18n/en.rs: удалён перевод "Demo campaign"
- src/i18n/ru.rs: удалён перевод "Демо-кампания"

**Status:** done

## 2026-12-14 11:35 — Исправление форматов патчей в промпте ИИ-мастера

**Request:** Исправить форматы state_patch в ответах ИИ — quests_update, memory_add, add_npcs, diary_note имели неверные имена полей, из-за чего патчи не применялись

**Changes:**
- src/ai/prompt.rs: добавлено детальное описание структуры вложенных объектов в state_patch (quests_update, memory_add, add_npcs, diary_note, npc_update, add_items, learn_power, add_equipment) с правильными именами полей

**Status:** done

## 2026-12-14 11:30 — Фоновая музыка в главном меню и игре

**Request:** Добавить фоновую музыку: в главном меню `phoenix-ascension_94954.mp3`, на игровом экране `echoes-of-ancient-realms_94978.mp3` из папки Music

**Changes:**
- Cargo.toml: добавлена зависимость `rodio` с поддержкой MP3
- src/app/music.rs: новый модуль MusicManager для управления фоновой музыкой (зацикливание, переключение треков, громкость)
- src/app/mod.rs: экспорт MusicManager
- src/app/app.rs: интеграция MusicManager — инициализация при старте, автовоспроизведение меню, переключение на игровую музыку при закрытии меню/загрузке игры, возврат к меню при открытии ESC
- Музыка играет из папки `Music/` рядом с исполняемым файлом

**Status:** done

## 2026-12-13 23:20 — Горячая клавиша ESC для главного меню

**Request:** Добавить горячую клавишу ESC для открытия/закрытия главного меню во время игры, но не при запуске игры

**Changes:**
- src/app/app.rs: в `update()` добавлена обработка ESC — переключает `main_menu.open` только если `genre().is_empty() == false` (игра уже началась); при открытии меню сбрасывается wizard создания игры и снимается фокус с ввода, при закрытии — возвращается фокус на ввод
- src/app/panels/input.rs: добавлен метод `blur()` для снятия фокуса с поля ввода

**Status:** done

## 2026-12-13 23:15 — Исправление кнопки «Продолжить» в главном меню

**Request:** При нажатии «Продолжить» появляются тосты «Не удалось сохранить игру» и «Продолжить», но главное меню не закрывается и не переходит к игре

**Changes:**
- src/app/app.rs: изменено условие реоткрытия главного меню с `history().is_empty()` на `genre().is_empty()` — загруженная игра может иметь пустую историю, но всегда имеет жанр
- src/persistence/save.rs: `save_named` теперь перезаписывает существующий файл (как `save`), а не возвращает ошибку `AlreadyExists` — исправляет ошибку автосохранения после «Продолжить»
- src/persistence/repository.rs: `InMemorySaveRepository::save_named` также позволяет перезапись для консистентности

**Status:** done

## 2026-12-13 23:00 — Исправление перехода из главного меню в игру после создания мира

**Request:** Переработать систему автосохранения: все сохранения в папке Saves, в главном меню кнопки "Сохранить игру" и "Загрузить игру", при загрузке показывать все ручные сохранения и последнее автосохранение, при сохранении позволяет ввести название

**Changes:**
- src/persistence/repository.rs: добавлен трейт SaveRepository с методами save_named, load_named, list_saves, delete_named; структура SaveInfo для метаданных сохранений
- src/persistence/save.rs: реализация FsSaveRepository с поддержкой именованных сохранений (файлы {name}.json) и автосохранения (autosave.json); список сохранений с сортировкой
- src/app/autosave.rs: упрощён Autosave — теперь использует save_named/load_named для autosave.json
- src/app/panels/main_menu.rs: добавлены действия SaveGame, LoadGame, SaveGameConfirm, LoadGameConfirm; диалоги сохранения (с вводом имени) и загрузки (список с выделением)
- src/i18n/keys.rs, ru.rs, en.rs: новые ключи MainMenuSaveGame, MainMenuLoadGame, MainMenuSave, MainMenuLoad, MainMenuSaveGameHint, MainMenuNoSaves, MainMenuAutoSaveLabel, ToastSaved, ToastLoaded, ToastLoadFailed
- src/app/app.rs: обработка новых действий, интеграция с репозиторием сохранений

**Status:** done

## 2026-12-13 22:00 — Главное меню игры

**Request:** Сделай главное меню игры, где будут кнопки: продолжить, новая игра, настройки, выход

**Changes:**
- src/app/panels/main_menu.rs: новый модуль панели главного меню с кнопками Продолжить, Новая игра, Настройки, Выход
- src/app/panels/mod.rs: добавлен модуль main_menu
- src/i18n/keys.rs: добавлены ключи MainMenuTitle, MainMenuSubtitle, MainMenuContinue, MainMenuNewGame, MainMenuSettings, MainMenuExit
- src/i18n/ru.rs, src/i18n/en.rs: переводы для новых ключей
- src/app/app.rs: интеграция главного меню — показывается при запуске, загружает сохранение при «Продолжить», открывает панели новой игры/настроек, закрывает приложение при «Выход»

**Status:** done

## 2026-12-13 21:30 — Исправление бага с дедупликацией NPC по общим именам

**Request:** Общие выражения для персонажей, по типу путник, искатель приключений, незнакомец в капюшоне и так далее, добавляются в персонажи и считаются одним и тем же персонажем, хотя они разные

**Changes:**
- src/domain/journal.rs: добавлена функция `is_generic_npc_name()` для проверки общих имён; обновлена `meet_npc()` для проверки роли и локации при дедупликации общих имён; общие имена (путник, искатель, незнакомец и др.) теперь создают отдельные NPC, если отличаются роль или локация
- src/domain/journal.rs: добавлены тесты `generic_npc_names_create_separate_entries` и `english_generic_names_also_separated` для проверки корректной работы

**Status:** done

## 2026-12-13 19:45 — Fix missing new_game module import in app.rs

**Request:** Fix compilation error: `new_game` module not imported in app.rs but used in test

**Changes:**
- src/app/app.rs: added `use crate::app::panels::new_game;` inside test function (was missing from panels import list)

**Status:** done

## 2026-12-13 19:30 — Система неизученного снаряжения (Unidentified Equipment)

**Request:** Добавить систему неизученного снаряжения: при находке вещи её модификаторы скрыты до идентификации; идентификация при надевании (бросок d20 против DC редкости); успешная идентификация генерирует случайные модификаторы по редкости; уникальные предметы гарантированно получают бонус и изъян.

**Changes:**
- src/domain/equipment.rs: добавлено поле `identified: bool` в `EquipItem`; конструктор `new_unidentified()`; методы `identify()`, `is_identified()`, `identification_dc()`; генерация случайных модификаторов `generate_random_modifiers()` по редкости (Common=1, Uncommon=1-2, Rare=1-3, Epic=2-3, Legendary=2-4, Unique=3-4); DC растёт с редкостью (10..20); уникальные предметы гарантированно получают бонус и изъян; тесты для всех сценариев
- src/domain/inventory.rs: `equip()` пытается идентифицировать вещь при надевании (бросок d20 против DC редкости); метод `identify_equipment()` для явной идентификации в сумке; тесты идентификации через сумку и при надевании
- Тесты: 8 новых тестов для equipment, 4 новых теста для inventory

**Status:** done

## 2026-12-13 19:35 — Fix missing Key enum variants for ability tooltips

**Request:** Fix compilation errors: Key enum was missing Ability*Tooltip variants used in character panel and i18n translations

**Changes:**
- src/i18n/keys.rs: added 6 missing enum variants (AbilityStrengthTooltip, AbilityDexterityTooltip, AbilityConstitutionTooltip, AbilityIntelligenceTooltip, AbilityWisdomTooltip, AbilityCharismaTooltip); updated ALL array size from 193 to 199

**Status:** done
