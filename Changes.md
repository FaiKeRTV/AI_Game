# Changelog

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
