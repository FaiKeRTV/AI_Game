# Changelog

## 2026-12-13 19:30 — Система неизученного снаряжения (Unidentified Equipment)

**Request:** Добавить систему неизученного снаряжения: при находке вещи её модификаторы скрыты до идентификации; идентификация при надевании (бросок d20 против DC редкости); успешная идентификация генерирует случайные модификаторы по редкости; уникальные предметы гарантированно получают бонус и изъян.

**Changes:**
- src/domain/equipment.rs: добавлено поле identified: bool в EquipItem; конструктор 
ew_unidentified(); методы identify(), is_identified(), identification_dc(); генерация случайных модификаторов generate_random_modifiers() по редкости (Common=1, Uncommon=1-2, Rare=1-3, Epic=2-3, Legendary=2-4, Unique=3-4); DC растёт с редкостью (10..20); уникальные предметы гарантированно получают и бонус, и изъян; тесты для всех сценариев
- src/domain/inventory.rs: equip() пытается идентифицировать вещь при надевании (бросок d20 против DC редкости); метод identify_equipment() для явной идентификации в сумке; тесты идентификации через сумку и при надевании
- Тесты: 8 новых тестов для equipment, 4 новых теста для inventory

**Status:** done

## 2026-12-13 19:35 — Fix missing Key enum variants for ability tooltips

**Request:** Fix compilation errors: Key enum was missing Ability*Tooltip variants used in character panel and i18n translations

**Changes:**
- src/i18n/keys.rs: added 6 missing enum variants (AbilityStrengthTooltip, AbilityDexterityTooltip, AbilityConstitutionTooltip, AbilityIntelligenceTooltip, AbilityWisdomTooltip, AbilityCharismaTooltip); updated ALL array size from 193 to 199

**Status:** done

## 2026-12-13 19:40 — Remove temporary fix script

**Request:** Remove fix.ps1 — temporary PowerShell script that duplicated the manual fix

**Changes:**
- deleted fix.ps1 (81 KB, contained 3 copies of keys.rs + encoding info)

**Status:** done
