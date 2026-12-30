"use strict";

const $ = (s, root = document) => root.querySelector(s);
const $$ = (s, root = document) => Array.from(root.querySelectorAll(s));
const ESC_MAP = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
const ESC_HAS = /[&<>"']/;
const ESC_ALL = /[&<>"']/g;
const esc = (s) => {
  if (s == null) return "";
  const str = String(s);
  return ESC_HAS.test(str) ? str.replace(ESC_ALL, (ch) => ESC_MAP[ch]) : str;
};

const ICO_CACHE = new Map();
function ico(name, cls = "") {
  const key = cls ? `${name}\x1f${cls}` : name;
  let html = ICO_CACHE.get(key);
  if (html === undefined) {
    html = `<svg class="ico${cls ? " " + cls : ""}"><use href="#i-${name}"/></svg>`;
    ICO_CACHE.set(key, html);
  }
  return html;
}

const I18N = {
  ru: {
    msg_select_btn: "Выбрать",
    edit_unsaved: "Изменено",
    edit_tab_write: "Редактор",
    edit_tab_preview: "Превью",
    edit_tab_diff: "Diff",
    edit_find_tip: "Найти и заменить (Ctrl+F)",
    edit_find_ph: "Найти...",
    edit_replace_ph: "Заменить на...",
    edit_replace_one: "Заменить",
    edit_replace_all: "Все",
    edit_diff_empty: "Изменений нет",
    edit_replaced_all: "Заменено совпадений: {n}",
    msg_sel_cat_tools: "Инструменты",
    msg_sel_cat_thinking: "Размышления",
    msg_sel_cat_errors: "Ошибки",
    bk_search_ph: "Фильтр по названию или операции...",
    bk_op_edit: "Правка",
    bk_op_batch_del: "Пакетное удаление",
    bk_op_del: "Удаление",
    bk_op_cut: "Обрезка",
    bk_op_del_conv: "Удаление чата",
    bk_op_slim: "Оптимизация",
    bk_op_notice: "Уведомления",
    bk_op_lock: "Блокировка",
    bk_op_restore: "До отката",
    bk_no_matches: "Нет совпадений по фильтру",
    inspector_title: "Инспектор",
    inspector_tip: "Инспектор чата (статус, контекст и действия)",
    inspector_status: "Статус среды",
    inspector_context: "Контекст",
    inspector_tools: "Действия",
    inspector_details: "Детали диалога",
    slim_btn_label: "Оптимизация контекста",
    insp_meta_env: "Среда",
    insp_meta_size: "Размер",
    insp_meta_updated: "Обновлён",
    insp_meta_project: "Проект",
    insp_meta_id: "ID сессии",
    edit_revert_tip: "Вернуть исходный текст",
    edit_expand_tip: "Развернуть окно",
    edit_shrink_tip: "Обычный размер",
    edit_discard_prompt: "Есть несохранённые изменения. Закрыть без сохранения?",
    edit_stay: "Остаться",
    edit_discard_close: "Закрыть",
    edit_save_hint: "Ctrl+Enter: сохранить",
    edit_stats: "{chars} симв · {lines} стр · ~{tok} ток.",
    edit_preview_empty: "Нет текста для предпросмотра",
    msg_select_tip: "Выбрать сообщения для массового удаления",
    msg_sel_selected: "выбрано",
    msg_sel_range_hint: "Рамка мышкой или Shift+клик",
    msg_sel_all: "Все видимые",
    msg_sel_none: "Снять все",
    msg_sel_clear: "Снять",
    msg_sel_delete: "Удалить ({n})",
    msg_sel_confirm: "Удалить {n}?",
    msg_del_preparing: "Подготовка ({n})...",
    msg_del_progress: "Удалено {done} из {total}",
    msg_del_in_chat: "в «{title}»",
    msg_del_phase_backup: "Копия",
    msg_del_phase_write: "Запись",
    msg_del_phase_removing: "Очистка",
    msg_del_phase_done: "Готово",
    toast_batch_deleted: "Удалено сообщений: {n}",
    notices_btn: "Уведомления",
    notices_title: "Системные уведомления",
    notices_type: "Тип уведомления",
    notices_text: "Текст уведомления",
    notices_text_ph: "Введите текст уведомления",
    notices_extra: "Дополнение к уведомлению",
    notices_extra_ph: "Дополнительный текст, если нужен",
    notices_append_hint: "Уведомление будет добавлено в конец диалога.",
    notices_info: "Информация",
    notices_notice: "Уведомление",
    notices_suggestion: "Подсказка",
    notices_warning: "Предупреждение",
    notices_safety_classifier: "Шаблон Safety Classifier",
    notices_safety_label: "Уведомление безопасности (Safety Classifier)",
    notices_count: "Уведомлений в диалоге: {n}",
    notices_none: "В этом диалоге нет уведомлений",
    notices_delete_hint: "Удаление охватывает весь диалог, включая ещё не загруженные уведомления.",
    notices_delete_all: "Удалить все",
    notices_add: "Добавить",
    notices_adding: "Добавление",
    notices_added: "Уведомление добавлено",
    notices_deleted: "Удалено уведомлений: {n}",
    notices_loading: "Читаем уведомления…",
    notices_enter_text: "Введите текст уведомления",
    tasks_btn: "Задачи",
    tasks_title: "Список задач",
    tasks_empty: "Задач пока нет. Добавьте пункт ниже или вставьте список строк.",
    tasks_add_ph: "Новая задача или вставьте список строк...",
    tasks_add_btn: "Добавить",
    tasks_mode_lbl: "Режим сохранения",
    tasks_mode_append: "Новая запись",
    tasks_mode_update: "Обновить последнюю",
    tasks_save: "Сохранить",
    tasks_saving: "Сохранение",
    tasks_saved: "Список задач сохранен",
    tasks_status_pending: "Ожидает",
    tasks_status_in_progress: "В работе",
    tasks_status_completed: "Выполнено",
    tasks_hint_new: "Будет добавлен новый план задач в конец диалога.",
    tasks_hint_existing: "Можно обновить последнюю запись задач или добавить новую.",
    tasks_progress: "{done} из {total} выполнено",
    tasks_need_one: "Добавьте хотя бы одну задачу с текстом.",
    tasks_move_up: "Переместить вверх",
    tasks_move_down: "Переместить вниз",
    tasks_remove: "Удалить задачу",
    tasks_loading: "Загружаем список задач...",
    tasks_source_update_plan: "UpdatePlan",
    tasks_source_todo_write: "TodoWrite",
    window_minimize: "Свернуть",
    window_maximize: "Развернуть",
    window_restore: "Восстановить",
    window_close: "Закрыть",

    all: "Все",
    search: "Поиск",
    clear: "Очистить",
    overview: "Обзор",
    overview_tip: "Обзор хранилищ",
    ov_title: "Локальный архив",
    ov_sub: "Диалоги Antigravity, Antigravity CLI, Codex, Claude и OpenCode на этом диске",
    backups: "Резервные копии",
    backups_short: "Копии",
    dialog_backups: "Копии диалога",
    refresh: "Обновить",
    hide_sidebar: "Скрыть панель",
    show_sidebar: "Показать панель",
    tg_channel: "Telegram-канал",
    cat_toggle: "Котик за курсором",
    about: "О K1tty Tools",
    privacy_tip: "Скрыть названия диалогов",
    privacy_on_tip: "Показать названия диалогов",
    winter_tip: "Включить зимнюю тему",
    winter_on_tip: "Отключить зимнюю тему",
    toast_winter_on: "Зимняя тема включена",
    toast_winter_off: "Зимняя тема отключена",
    service: "Служебные",
    service_tip: "Команды, выводы и размышления",
    lock: "Забанить",
    unlock: "Разбанить",
    lock_tip: "Заблокировать чат",
    unlock_tip: "Разблокировать чат",
    storages: "Хранилища",
    recent: "Недавние",
    stat_dialogs: "Всего диалогов",
    stat_storages: "{a} из {b} хранилищ",
    stat_disk: "Объём на диске",
    stat_largest: "крупнейший: {v}",
    stat_no_files: "файлов нет",
    stat_procs: "Активные процессы",
    stat_backups: "Резервные копии",
    stat_backups_sub: "{n} копий",
    stat_backups_empty: "копий нет",
    ov_backups_title: "Резервные копии",
    auto_backup: "Автоматические копии",
    auto_backup_hint: "Перед правкой и удалением",
    auto_backup_tip: "Автоматически создавать резервную копию перед правкой и удалением",
    toast_autobk_on: "Автобекап включён",
    toast_autobk_off: "Автобекап отключён: правки не будут занимать место на диске",
    explore: "Исследовать",
    clean_all: "Очистить",
    disk_chats: "Диалоги",
    disk_backups: "Бекапы",
    disk_total: "Всего: {v}",
    bk_none_short: "нет копий",
    rep_status: "Статус",
    rep_ok: "Успешно",
    rep_integrity: "Целостность БД",
    rep_backup: "Резервная копия",
    rep_backup_off: "Не создавалась (автобекап выкл.)",
    rep_dialog: "Диалог",
    rep_step: "Позиция",
    rep_removed: "Удалено",
    rep_freed: "Освобождено",
    rep_patched: "Изменено записей",
    rep_turns: "Обработано ходов",
    rep_files_removed: "Удалено файлов",
    rep_copy_path: "Копировать путь",
    rep_path_copied: "Путь скопирован",
    reveal_in_explorer: "Открыть в проводнике",
    reveal_desktop_only: "Открытие файлов доступно в десктопном приложении",
    tm_copy: "Копировать",
    tm_cut: "Вырезать",
    tm_copy_tex: "Копировать формулу (TeX)",
    tm_copy_code: "Копировать код",
    tm_copy_link: "Копировать ссылку",
    tm_copy_path: "Копировать путь",
    tm_copy_cell: "Копировать ячейку",
    tm_copy_table: "Копировать таблицу (Markdown)",
    tm_copy_msg: "Копировать сообщение (Markdown)",
    tm_select_msg: "Выделить сообщение",
    tm_select_all: "Выделить всё",
    tm_copied: "Скопировано",
    stat_busy_files: "есть занятые файлы",
    stat_no_procs: "приложения не запущены",
    recent_of: "{a} из {b}",
    no_dialogs: "Нет диалогов",
    no_dialogs_yet: "Диалогов пока нет",
    no_messages: "Сообщений нет",
    no_backups: "Копий пока нет",
    no_preview: "Нет записей для предпросмотра",
    status_ready: "Готов",
    status_not_found: "Не найден",
    status_busy: "Файлы заняты",
    status_active: "Активен",
    status_ro: "Только чтение",
    pill_running: "{name} открыт",
    pill_blocked: "{name} занят",
    pill_live_unlocked: "Live Unlock",
    pill_auto_hub: "Auto Hub",
    auto_restart_hub: "Авто-рестарт Antigravity Hub",
    auto_restart_hub_hint: "Авто-анлок БД и релоад Hub после правки",
    running_guard_banner: "Файл диалога занят {name} · Закройте этот диалог или приложение для редактирования",
    running_guard_unlock_banner: "Файл диалога занят {name} · Можно разблокировать БД для WAL-правки или включить авто-рестарт Hub",
    live_unlocked_banner: "Live Unlock активен · WAL-запись в БД {name} открыта. После правки переоткройте диалог или перезапустите Hub",
    auto_hub_banner: "Авто-рестарт Hub включён · БД {name} разблокирована, после сохранения language_server перезапустится сам",
    auto_hub_on_btn: "Авто-рестарт Hub",
    auto_hub_off_btn: "Откл. авто-рестарт",
    toast_autohub_on: "Авто-рестарт Antigravity Hub включён (авто-анлок БД + релоад после правки)",
    toast_autohub_off: "Авто-рестарт Antigravity Hub выключен",
    unlock_db_btn: "Разблокировать БД",
    relock_db_btn: "Вернуть защиту",
    restart_hub_btn: "Перезапустить Hub",
    unlocking_db: "Разблокировка...",
    restarting_hub: "Перезапуск Hub...",
    toast_db_unlocked: "БД разблокирована (Live Unlock · WAL)",
    toast_db_relocked: "Защита присутствия возвращена",
    toast_hub_restarted: "Hub {name} перезапущен (PID: {pids})",
    toast_hub_not_found: "Активный процесс Hub {name} не найден",
    toast_close_app_first: "Файл занят {name} · Закройте диалог или приложение",
    actions: "Действия",
    open: "Открыть",
    copy_id: "Копировать ID",
    lock_chat: "Забанить чат",
    delete_conv: "Удалить диалог",
    confirm_delete: "Подтвердить удаление",
    confirm: "Подтвердить",
    edit: "Изменить",
    delete: "Удалить",
    cut_above: "Выше",
    cut_below: "Обрезать",
    cut_head_title: "Удалить всё выше",
    cut_tail_title: "Обрезать после",
    cut: "Обрезка",
    cancel: "Отмена",
    save: "Сохранить",
    saving: "Сохранение",
    deleting: "Удаление",
    loading: "Загрузка",
    restoring: "Откат",
    restore: "Восстановить",
    close: "Закрыть",
    done: "Готово",
    saved: "Сохранено",
    yes: "Да",
    no: "Нет",
    unlocking: "Снятие",
    locking: "Блокировка",
    lock_modal_title: "Заблокировать чат",
    lock_reason_lbl: "Текст ошибки",
    lock_reason_ph: "Причина блокировки",
    lock_code_lbl: "Код политики",
    lock_apply: "Заблокировать",
    custom_reason: "Своя причина",
    scroll_bottom: "Вниз",
    start_line: "Начало диалога",
    load_more: "Ранние сообщения",
    you: "Вы",
    tool: "Инструмент",
    system: "Система",
    error: "Ошибка",
    empty: "Пусто",
    transcript_only: "только в транскрипте",
    show_more: "Показать полностью",
    expand_full_btn: "Показать полностью ({size})",
    loading_full_btn: "Загрузка...",
    truncated_notice: "Показано начало большого сообщения",
    collapse: "Свернуть",
    copy: "Копировать",
    copied: "Скопировано",
    stats_items: "записей",
    stats_lines: "строк",
    stats_size: "объём",
    calc: "расчёт",
    backup_note: "Копия:",
    leaks_found: "Найдены следы ({n}):",
    leaks_none: "Следов удалённого текста не найдено",
    welcome_title: "Добро пожаловать в K1tty Tools",
    welcome_desc: "Редактируй и чисти чаты, снимай баны и откатывай историю в пару кликов",
    welcome_lang_label: "Язык интерфейса",
    welcome_skip: "Пропустить",
    welcome_choose_look: "Выберите оформление",
    welcome_choose_look_sub: "Классические и уютные темы с пиксельными котиками",
    welcome_back: "Назад",
    welcome_start: "Начать работу",
    continue: "Продолжить",
    select_chats_tip: "Выделить несколько чатов",
    select_chats: "Выбрать несколько",
    select_all: "Выбрать все",
    deselect_all: "Снять выбор",
    selected_n: "Выбрано: {n}",
    export_short: "Экспорт",
    batch_exported: "Экспортировано чатов: {n}",
    batch_deleted: "Удалено чатов: {n}",
    batch_skipped_locked: "Пропущено занятых чатов: {n}",
    fulltext_search_tip: "Полнотекстовый поиск по содержимому сообщений",
    fulltext_searching: "Ищем по содержимому…",
    fulltext_hint: "Введите минимум 2 символа для поиска по тексту чатов",
    fulltext_hits: "совпадений: {n}",
    find_in_chat_tip: "Поиск по диалогу (Ctrl+F)",
    find_in_chat_ph: "Поиск по всему диалогу",
    prev_match: "Предыдущее совпадение",
    next_match: "Следующее совпадение",
    find_no_matches: "Нет совпадений",
    find_whole_word: "Точное слово",
    slim_tip: "Очистить thinking и тяжелые шаги",
    slim_title: "Оптимизация контекста",
    slim_opt_thinking: "Удалить размышления (thinking)",
    slim_opt_tools: "Сократить тяжелые выводы инструментов",
    slim_threshold_lbl: "Порог размера вывода",
    slim_heaviest_lbl: "Самые тяжелые шаги",
    slim_apply: "Очистить",
    slim_unsupported: "Для этого провайдера доступен просмотр веса контекста; очистка thinking и выводов поддерживается для Claude, Codex и OpenCode.",
    slim_nothing: "Нет шагов, подходящих под выбранные условия очистки.",
    slim_savings_txt: "Будет обработано шагов: {n} · Освободится {size} (~{tok} ток.)",
    slim_done: "Очищено: освобождено {size} (~{tok} ток.)",
    slim_total_tok: "Всего в контексте",
    slim_think_tok: "Thinking",
    slim_tool_tok: "Инструменты",
    tok_unit: "ток.",
    pin_chat: "Закрепить",
    unpin_chat: "Открепить",
    toast_pinned: "Чат закреплен",
    toast_unpinned: "Чат откреплен",
    palette_tip: "Палитра команд (Ctrl+K)",
    palette_ph: "Найти чат, сменить тему или выполнить действие",
    palette_chats: "Диалоги",
    palette_actions: "Действия",
    palette_themes: "Темы оформления",
    palette_empty: "Ничего не найдено",
    palette_open_settings: "Открыть настройки",
    palette_toggle_fulltext: "Полнотекстовый поиск по всем чатам",
    palette_toggle_select: "Режим выбора нескольких чатов",
    palette_toggle_privacy: "Переключить режим приватности",
    palette_open_slim: "Оптимизация контекста и thinking",
    palette_open_generate: "Сгенерировать диалог",
    gen_title: "Сгенерировать диалог",
    gen_btn_open: "Сгенерировать диалог",
    gen_step_setup: "Настройка",
    gen_step_preview: "Предпросмотр",
    gen_free_badge: "Free",
    gen_prov_custom: "Свой API",
    gen_api_key_lbl: "API-ключ",
    gen_key_missing: "не задан",
    gen_key_optional: "необязателен локально",
    gen_key_env: "из {env}",
    gen_edit_key: "Изменить",
    gen_close_key: "Скрыть",
    gen_refresh_models: "Обновить список моделей",
    gen_models_refresh_short: "Модели",
    gen_base_url_lbl: "Base URL (OpenAI-совместимый)",
    gen_toggle_key_vis: "Показать или скрыть ключ",
    gen_save_check: "Сохранить",
    gen_clear_key: "Удалить",
    gen_hint_openrouter: "Бесплатные модели (:free) и платные через единый ключ. Ключ хранится локально:",
    gen_hint_deepseek: "Ключ хранится локально и отправляется только на https://api.deepseek.com:",
    gen_hint_custom: "Любой OpenAI-совместимый URL (Ollama, LM Studio, vLLM, Groq, Together и др.). Для localhost ключ не обязателен.",
    gen_model_lbl: "Модель",
    gen_free_only_btn: "Только бесплатные",
    gen_free_only_count: "Только бесплатные ({n})",
    gen_model_ph: "Выберите или введите ID модели...",
    gen_model_list_aria: "Открыть список моделей",
    gen_model_empty: "Ничего не найдено. Можно ввести любой ID модели вручную.",
    gen_effort_lbl: "Уровень размышлений (Effort)",
    gen_temp_lbl: "Температура",
    gen_context_mode_lbl: "Контекст проекта",
    gen_context_mode_sub: "Привязка к папке на рабочем столе или чистое общение на тему",
    gen_mode_folder: "С папкой",
    gen_mode_plain: "Без папки",
    gen_folder_ph: "Путь к папке на рабочем столе",
    gen_desktop_reset_tip: "Подставить рабочий стол",
    gen_desktop_short: "Desktop",
    gen_pick_folder_tip: "Выбрать папку",
    gen_folder_hint: "По умолчанию подставляется рабочий стол. Можно указать любую папку проекта.",
    gen_topic_lbl: "Сценарий и тема диалога",
    gen_topic_ph: "Опишите, о чем должно было быть общение с ИИ: тема, задачи, тон, ключевые шаги контекста...",
    gen_length_lbl: "Объем диалога",
    gen_len_short: "Короткий",
    gen_len_medium: "Средний",
    gen_len_long: "Длинный",
    gen_len_custom: "Свой",
    gen_turns_lbl: "Обменов (пар сообщений):",
    gen_lang_lbl: "Язык диалога",
    gen_lang_auto: "Авто (по описанию)",
    gen_tools_lbl: "Добавить шаги инструментов и thinking",
    gen_tools_hint: "Генерирует реалистичные вызовы инструментов (tool_use / tool_result) и блоки размышлений",
    gen_advanced_lbl: "Системный промпт и доп. настройки",
    gen_custom_badge: "Изменен",
    gen_sys_template_lbl: "Системный промпт генератора",
    gen_reset_prompt: "Сбросить",
    gen_sys_template_ph: "Инструкции для модели-генератора...",
    gen_contract_summary: "Обязательный JSON-формат (добавляется автоматически)",
    gen_opt_title_lbl: "Название чата (необязательно)",
    gen_opt_title_ph: "Сгенерируется автоматически, если оставить пустым",
    gen_sys_prompt_lbl: "Системный промпт внутри чата (необязательно)",
    gen_sys_prompt_ph: "Внутренние инструкции, которые добавятся в начало сохраненного чата",
    gen_target_lbl: "Целевая площадка для сохранения",
    gen_error_title: "Ошибка генерации",
    gen_save_failed: "Не удалось сохранить диалог",
    gen_loading_title: "Генерация диалога",
    gen_phase_connect: "Подключение к модели",
    gen_phase_compose: "Генерация реплик диалога",
    gen_phase_format: "Сборка и проверка структуры",
    gen_loading_meta: "{provider} · {model} · effort: {effort}",
    gen_run_btn: "Сгенерировать",
    gen_back_btn: "Назад",
    gen_regen_btn: "Перегенерировать",
    gen_save_btn: "Сохранить в {prov}",
    gen_saving_btn: "Сохранение...",
    gen_need_key: "Укажите API-ключ для {provider} перед генерацией.",
    gen_need_topic: "Опишите тему или сценарий будущего диалога.",
    gen_toast_models_ok: "Модели {provider} обновлены ({n})",
    gen_toast_key_cleared: "API-ключ {provider} удален",
    gen_toast_prompt_reset: "Системный промпт сброшен на стандартный",
    gen_toast_saved: "Диалог сохранен в {prov}",
    gen_stat_turns: "ходов: {n}",
    gen_stat_msgs: "записей: {n}",
    gen_stat_tools: "инструментов: {n}",
    gen_stat_thinking: "thinking: {n}",
    gen_drafts_btn: "Сохраненные",
    gen_drafts_title: "Сохраненные генерации",
    gen_drafts_sub: "Каждый сгенерированный диалог сохраняется автоматически и не пропадает при закрытии окна.",
    gen_drafts_empty: "Сохраненных генераций пока нет",
    gen_draft_open: "Открыть",
    gen_draft_deleted: "Черновик удален",
    gen_resume_label: "Есть сгенерированный диалог",
    gen_resume_btn: "Открыть предпросмотр",
    jump_latest: "К последним сообщениям",
    gen_role_user: "Пользователь",
    gen_role_assistant: "Ассистент",
    gen_role_system: "Системный промпт",
    gen_role_thinking: "Размышления",
    gen_role_tool_use: "Инструмент: {name}",
    gen_role_tool_result: "Вывод: {name}",
    gen_cannot_delete_last: "В диалоге должно остаться хотя бы одно сообщение",
    welcome_sign_prefix: "с любовью от",
    welcome_sign_names: "quesada & k1ttyf <3",
    unlocker_default: "Этот диалог заблокирован. Хотите снять блокировку?",
    toast_reconnected: "Соединение восстановлено",
    toast_reconnecting: "Переподключение",
    toast_id_copied: "ID скопирован",
    toast_conv_deleted: "Диалог удалён",
    toast_undo: "Отменить",
    toast_conv_restored: "Диалог восстановлен",
    toast_empty_text: "Текст пустой",
    toast_unlocked: "Чат разблокирован",
    toast_codex_only: "Блокировка поддерживается для Codex",
    toast_enter_reason: "Укажите причину блокировки",
    toast_locked: "Чат заблокирован",
    toast_step_deleted: "Шаг удалён",
    toast_restored: "Восстановлено",
    err_no_conn: "Нет соединения с сервером",
    err_conn_drop: "Соединение разорвано",
    err_conn_lost: "Соединение потеряно",
    err_server: "Ошибка сервера",
    err_timeout: "Таймаут операции: {op}",
    err_op: "Ошибка операции",
    phase_running: "Выполнение",
    phase_start: "Подготовка",
    phase_backup: "Резервная копия",
    phase_cut: "Удаление",
    phase_edit: "Сохранение",
    phase_lock: "Блокировка",
    phase_unlock: "Разблокировка",
    phase_restore: "Восстановление",
    phase_leak: "Проверка следов",
    phase_read: "Чтение истории",
    phase_write: "Запись диалога",
    phase_done: "Готово",
    import_k1tty: "Импорт .k1tty",
    import_short: "Импорт",
    export_k1tty: "Экспорт .k1tty",
    convert_chat: "Конвертировать",
    convert_title: "Конвертировать чат",
    compression_preset: "Сжатие",
    preset_fast: "Быстрый",
    preset_balanced: "Баланс",
    preset_ultra: "Ультра",
    include_service_steps: "Включить служебные шаги",
    export_btn: "Экспортировать",
    exporting: "Упаковка",
    export_ready: "Архив .k1tty готов",
    download_again: "Скачать ещё раз",
    target_provider: "Целевая среда",
    chat_title_lbl: "Название чата",
    convert_btn: "Конвертировать",
    converting: "Конвертация",
    toast_converted: "Чат конвертирован в {prov}",
    drop_k1tty_hint: "Выберите или перетащите файл .k1tty",
    import_btn: "Импортировать",
    importing: "Импорт",
    toast_imported: "Чат импортирован в {prov}",
    import_failed: "Не удалось импортировать чат",
    inspecting: "Проверка архива",
    pack_entries: "записей",
    pack_saved: "сжатие",
    pack_time: "мс",
    inspect_bk: "Исследовать",
    bk_research_banner: "Режим исследования копии · Только чтение",
    exit_research: "Выйти",
    delete_all_backups: "Удалить все копии",
    delete_all_bk_title: "Удалить все резервные копии",
    delete_all_bk_warn: "Будут безвозвратно удалены все резервные копии со всех хранилищ:",
    delete_all_confirm: "Удалить всё",
    deleting_all: "Очистка",
    bk_count_lbl: "{n} коп.",
    bk_total_lbl: "Итого к удалению",
    toast_bk_deleted: "Копия удалена · освобождено {size}",
    toast_all_bk_deleted: "Удалено {n} копий · освобождено {size}",
    subagent_tag: "Субагент",
    subagent_child_tag: "Дочерний чат",
    subagent_linked_to: "Привязан к чату:",
    subagent_open_parent: "Открыть чат",
    subagent_list_label: "Вложенные чаты ({n})",
    subagent_show_list: "Показать",
    subagent_hide_list: "Скрыть",
    subagent_toggle_tree: "Показать вложенные чаты",
    subagent_count_badge: "{n} субаг.",
    bk_cleanup_done: "Очистка резервных копий завершена",
    bk_deleted_count: "Удалено копий",
    bk_freed_space: "Освобождено",
    u_b: "Б",
    u_kb: "КБ",
    u_mb: "МБ",
    u_gb: "ГБ",
    u_steps: "ш.",
    u_files: "ф.",
    date_locale: "ru-RU",
  },
  uk: {
    msg_select_btn: "Вибрати",
    edit_unsaved: "Змінено",
    edit_tab_write: "Редактор",
    edit_tab_preview: "Перегляд",
    edit_tab_diff: "Diff",
    edit_find_tip: "Знайти та замінити (Ctrl+F)",
    edit_find_ph: "Знайти...",
    edit_replace_ph: "Замінити на...",
    edit_replace_one: "Замінити",
    edit_replace_all: "Усі",
    edit_diff_empty: "Змін немає",
    edit_replaced_all: "Замінено збігів: {n}",
    msg_sel_cat_tools: "Інструменти",
    msg_sel_cat_thinking: "Міркування",
    msg_sel_cat_errors: "Помилки",
    bk_search_ph: "Фільтр за назвою або операцією...",
    bk_op_edit: "Правка",
    bk_op_batch_del: "Пакетне видалення",
    bk_op_del: "Видалення",
    bk_op_cut: "Обрізка",
    bk_op_del_conv: "Видалення чату",
    bk_op_slim: "Оптимізація",
    bk_op_notice: "Сповіщення",
    bk_op_lock: "Блокування",
    bk_op_restore: "До відкату",
    bk_no_matches: "Немає збігів за фільтром",
    inspector_title: "Інспектор",
    inspector_tip: "Інспектор чату (статус, контекст і дії)",
    inspector_status: "Стан середовища",
    inspector_context: "Контекст",
    inspector_tools: "Дії",
    inspector_details: "Деталі діалогу",
    slim_btn_label: "Оптимізація контексту",
    insp_meta_env: "Середовище",
    insp_meta_size: "Розмір",
    insp_meta_updated: "Оновлено",
    insp_meta_project: "Проєкт",
    insp_meta_id: "ID сесії",
    edit_revert_tip: "Повернути початковий текст",
    edit_expand_tip: "Розгорнути вікно",
    edit_shrink_tip: "Звичайний розмір",
    edit_discard_prompt: "Є незбережені зміни. Закрити без збереження?",
    edit_stay: "Залишитись",
    edit_discard_close: "Закрити",
    edit_save_hint: "Ctrl+Enter: зберегти",
    edit_stats: "{chars} симв · {lines} рядк · ~{tok} ток.",
    edit_preview_empty: "Немає тексту для перегляду",
    msg_select_tip: "Вибрати повідомлення для масового видалення",
    msg_sel_selected: "вибрано",
    msg_sel_range_hint: "Рамка мишею або Shift+клік",
    msg_sel_all: "Усі видимі",
    msg_sel_none: "Зняти всі",
    msg_sel_clear: "Скинути",
    msg_sel_delete: "Видалити ({n})",
    msg_sel_confirm: "Видалити {n}?",
    msg_del_preparing: "Підготовка ({n})...",
    msg_del_progress: "Видалено {done} з {total}",
    msg_del_in_chat: "у «{title}»",
    msg_del_phase_backup: "Копія",
    msg_del_phase_write: "Запис",
    msg_del_phase_removing: "Очищення",
    msg_del_phase_done: "Готово",
    toast_batch_deleted: "Видалено повідомлень: {n}",
    notices_btn: "Сповіщення",
    notices_title: "Системні сповіщення",
    notices_type: "Тип сповіщення",
    notices_text: "Текст сповіщення",
    notices_text_ph: "Введіть текст сповіщення",
    notices_extra: "Доповнення до сповіщення",
    notices_extra_ph: "Додатковий текст, якщо потрібен",
    notices_append_hint: "Сповіщення буде додано в кінець діалогу.",
    notices_info: "Інформація",
    notices_notice: "Сповіщення",
    notices_suggestion: "Підказка",
    notices_warning: "Попередження",
    notices_safety_classifier: "Шаблон Safety Classifier",
    notices_safety_label: "Сповіщення безпеки (Safety Classifier)",
    notices_count: "Сповіщень у діалозі: {n}",
    notices_none: "У цьому діалозі немає сповіщень",
    notices_delete_hint: "Видалення охоплює весь діалог, включно з ще не завантаженими сповіщеннями.",
    notices_delete_all: "Видалити всі",
    notices_add: "Додати",
    notices_adding: "Додавання",
    notices_added: "Сповіщення додано",
    notices_deleted: "Видалено сповіщень: {n}",
    notices_loading: "Читаємо сповіщення…",
    notices_enter_text: "Введіть текст сповіщення",
    tasks_btn: "Задачі",
    tasks_title: "Список задач",
    tasks_empty: "Задач поки немає. Додайте пункт нижче або вставте список рядків.",
    tasks_add_ph: "Нова задача або вставте список рядків...",
    tasks_add_btn: "Додати",
    tasks_mode_lbl: "Режим збереження",
    tasks_mode_append: "Новий запис",
    tasks_mode_update: "Оновити останній",
    tasks_save: "Зберегти",
    tasks_saving: "Збереження",
    tasks_saved: "Список задач збережено",
    tasks_status_pending: "Очікує",
    tasks_status_in_progress: "У роботі",
    tasks_status_completed: "Виконано",
    tasks_hint_new: "Буде додано новий план задач у кінець діалогу.",
    tasks_hint_existing: "Можна оновити останній запис задач або додати новий.",
    tasks_progress: "{done} з {total} виконано",
    tasks_need_one: "Додайте хоча б одну задачу з текстом.",
    tasks_move_up: "Перемістити вгору",
    tasks_move_down: "Перемістити вниз",
    tasks_remove: "Видалити задачу",
    tasks_loading: "Завантажуємо список задач...",
    tasks_source_update_plan: "UpdatePlan",
    tasks_source_todo_write: "TodoWrite",
    window_minimize: "Згорнути",
    window_maximize: "Розгорнути",
    window_restore: "Відновити",
    window_close: "Закрити",

    all: "Усі",
    search: "Пошук",
    clear: "Очистити",
    overview: "Огляд",
    overview_tip: "Огляд сховищ",
    ov_title: "Локальний архів",
    ov_sub: "Діалоги Antigravity, Antigravity CLI, Codex, Claude та OpenCode на цьому диску",
    backups: "Резервні копії",
    backups_short: "Копії",
    dialog_backups: "Копії діалогу",
    refresh: "Оновити",
    hide_sidebar: "Сховати панель",
    show_sidebar: "Показати панель",
    tg_channel: "Telegram-канал",
    cat_toggle: "Котик за курсором",
    about: "Про K1tty Tools",
    privacy_tip: "Приховати назви діалогів",
    privacy_on_tip: "Показати назви діалогів",
    winter_tip: "Увімкнути зимову тему",
    winter_on_tip: "Вимкнути зимову тему",
    toast_winter_on: "Зимову тему увімкнено",
    toast_winter_off: "Зимову тему вимкнено",
    service: "Службові",
    service_tip: "Команди, виводи та міркування",
    lock: "Забанити",
    unlock: "Розбанити",
    lock_tip: "Заблокувати чат",
    unlock_tip: "Розблокувати чат",
    storages: "Сховища",
    recent: "Останні",
    stat_dialogs: "Усього діалогів",
    stat_storages: "{a} з {b} сховищ",
    stat_disk: "Обсяг на диску",
    stat_largest: "найбільший: {v}",
    stat_no_files: "файлів немає",
    stat_procs: "Активні процеси",
    stat_backups: "Резервні копії",
    stat_backups_sub: "{n} копій",
    stat_backups_empty: "копій немає",
    ov_backups_title: "Резервні копії",
    auto_backup: "Автоматичні копії",
    auto_backup_hint: "Перед правкою та видаленням",
    auto_backup_tip: "Автоматично створювати резервну копію перед правкою та видаленням",
    toast_autobk_on: "Автобекап увімкнено",
    toast_autobk_off: "Автобекап вимкнено: правки не займатимуть місце на диску",
    explore: "Дослідити",
    clean_all: "Очистити",
    disk_chats: "Діалоги",
    disk_backups: "Бекапи",
    disk_total: "Усього: {v}",
    bk_none_short: "немає копій",
    rep_status: "Статус",
    rep_ok: "Успішно",
    rep_integrity: "Цілісність БД",
    rep_backup: "Резервна копія",
    rep_backup_off: "Не створювалась (автобекап вимк.)",
    rep_dialog: "Діалог",
    rep_step: "Позиція",
    rep_removed: "Видалено",
    rep_freed: "Звільнено",
    rep_patched: "Змінено записів",
    rep_turns: "Оброблено ходів",
    rep_files_removed: "Видалено файлів",
    rep_copy_path: "Копіювати шлях",
    rep_path_copied: "Шлях скопійовано",
    reveal_in_explorer: "Відкрити у провіднику",
    reveal_desktop_only: "Відкриття файлів доступне у десктопному застосунку",
    tm_copy: "Копіювати",
    tm_cut: "Вирізати",
    tm_copy_tex: "Копіювати формулу (TeX)",
    tm_copy_code: "Копіювати код",
    tm_copy_link: "Копіювати посилання",
    tm_copy_path: "Копіювати шлях",
    tm_copy_cell: "Копіювати клітинку",
    tm_copy_table: "Копіювати таблицю (Markdown)",
    tm_copy_msg: "Копіювати повідомлення (Markdown)",
    tm_select_msg: "Виділити повідомлення",
    tm_select_all: "Виділити все",
    tm_copied: "Скопійовано",
    stat_busy_files: "є зайняті файли",
    stat_no_procs: "застосунки не запущено",
    recent_of: "{a} з {b}",
    no_dialogs: "Немає діалогів",
    no_dialogs_yet: "Діалогів поки немає",
    no_messages: "Повідомлень немає",
    no_backups: "Копій поки немає",
    no_preview: "Немає записів для перегляду",
    status_ready: "Готовий",
    status_not_found: "Не знайдено",
    status_busy: "Файли зайняті",
    status_active: "Активний",
    status_ro: "Лише читання",
    pill_running: "{name} відкрито",
    pill_blocked: "{name} зайнятий",
    pill_live_unlocked: "Live Unlock",
    pill_auto_hub: "Auto Hub",
    auto_restart_hub: "Авто-рестарт Antigravity Hub",
    auto_restart_hub_hint: "Авто-анлок БД і релоад Hub після правки",
    running_guard_banner: "Файл діалогу зайнятий {name} · Закрийте цей діалог або застосунок для редагування",
    running_guard_unlock_banner: "Файл діалогу зайнятий {name} · Можна розблокувати БД для WAL-правки або увімкнути авто-рестарт Hub",
    live_unlocked_banner: "Live Unlock активний · WAL-запис у БД {name} відкрито. Після правки перевідкрийте діалог або перезапустіть Hub",
    auto_hub_banner: "Авто-рестарт Hub увімкнено · БД {name} розблоковано, після збереження language_server перезапуститься сам",
    auto_hub_on_btn: "Авто-рестарт Hub",
    auto_hub_off_btn: "Вимк. авто-рестарт",
    toast_autohub_on: "Авто-рестарт Antigravity Hub увімкнено (авто-анлок БД + релоад після правки)",
    toast_autohub_off: "Авто-рестарт Antigravity Hub вимкнено",
    unlock_db_btn: "Розблокувати БД",
    relock_db_btn: "Повернути захист",
    restart_hub_btn: "Перезапустити Hub",
    unlocking_db: "Розблокування...",
    restarting_hub: "Перезапуск Hub...",
    toast_db_unlocked: "БД розблоковано (Live Unlock · WAL)",
    toast_db_relocked: "Захист присутності повернуто",
    toast_hub_restarted: "Hub {name} перезапущено (PID: {pids})",
    toast_hub_not_found: "Активний процес Hub {name} не знайдено",
    toast_close_app_first: "Файл зайнятий {name} · Закрийте діалог або застосунок",
    actions: "Дії",
    open: "Відкрити",
    copy_id: "Копіювати ID",
    lock_chat: "Забанити чат",
    delete_conv: "Видалити діалог",
    confirm_delete: "Підтвердити видалення",
    confirm: "Підтвердити",
    edit: "Змінити",
    delete: "Видалити",
    cut_above: "Вище",
    cut_below: "Обрізати",
    cut_head_title: "Видалити все вище",
    cut_tail_title: "Обрізати після",
    cut: "Обрізка",
    cancel: "Скасувати",
    save: "Зберегти",
    saving: "Збереження",
    deleting: "Видалення",
    loading: "Завантаження",
    restoring: "Відкат",
    restore: "Відновити",
    close: "Закрити",
    done: "Готово",
    saved: "Збережено",
    yes: "Так",
    no: "Ні",
    unlocking: "Зняття",
    locking: "Блокування",
    lock_modal_title: "Заблокувати чат",
    lock_reason_lbl: "Текст помилки",
    lock_reason_ph: "Причина блокування",
    lock_code_lbl: "Код політики",
    lock_apply: "Заблокувати",
    custom_reason: "Своя причина",
    scroll_bottom: "Донизу",
    start_line: "Початок діалогу",
    load_more: "Раніші повідомлення",
    you: "Ви",
    tool: "Інструмент",
    system: "Система",
    error: "Помилка",
    empty: "Порожньо",
    transcript_only: "лише в транскрипті",
    show_more: "Показати повністю",
    expand_full_btn: "Показати повністю ({size})",
    loading_full_btn: "Завантаження...",
    truncated_notice: "Показано початок великого повідомлення",
    collapse: "Згорнути",
    copy: "Копіювати",
    copied: "Скопійовано",
    stats_items: "записів",
    stats_lines: "рядків",
    stats_size: "обсяг",
    calc: "розрахунок",
    backup_note: "Копія:",
    leaks_found: "Знайдено сліди ({n}):",
    leaks_none: "Слідів видаленого тексту не знайдено",
    welcome_title: "Ласкаво просимо до K1tty Tools",
    welcome_desc: "Редагуй і чисти чати, знімай бани та відкочуй історію в пару кліків",
    welcome_lang_label: "Мова інтерфейсу",
    welcome_skip: "Пропустити",
    welcome_choose_look: "Оберіть оформлення",
    welcome_choose_look_sub: "Класичні та затишні теми з піксельними котиками",
    welcome_back: "Назад",
    welcome_start: "Почати роботу",
    continue: "Продовжити",
    select_chats_tip: "Виділити кілька чатів",
    select_chats: "Обрати кілька",
    select_all: "Обрати всі",
    deselect_all: "Зняти вибір",
    selected_n: "Обрано: {n}",
    export_short: "Експорт",
    batch_exported: "Експортовано чатів: {n}",
    batch_deleted: "Видалено чатів: {n}",
    batch_skipped_locked: "Пропущено зайнятих чатів: {n}",
    fulltext_search_tip: "Повнотекстовий пошук за вмістом повідомлень",
    fulltext_searching: "Шукаємо за вмістом…",
    fulltext_hint: "Введіть щонайменше 2 символи для пошуку по тексту чатів",
    fulltext_hits: "збігів: {n}",
    find_in_chat_tip: "Пошук у діалозі (Ctrl+F)",
    find_in_chat_ph: "Пошук по всьому діалогу",
    prev_match: "Попередній збіг",
    next_match: "Наступний збіг",
    find_no_matches: "Немає збігів",
    find_whole_word: "Точне слово",
    slim_tip: "Очистити thinking і важкі кроки",
    slim_title: "Оптимізація контексту",
    slim_opt_thinking: "Видалити міркування (thinking)",
    slim_opt_tools: "Скоротити важкі виводи інструментів",
    slim_threshold_lbl: "Поріг розміру виводу",
    slim_heaviest_lbl: "Найважчі кроки",
    slim_apply: "Очистити",
    slim_unsupported: "Для цього провайдера доступний перегляд ваги контексту; очищення thinking і виводів підтримується для Claude, Codex і OpenCode.",
    slim_nothing: "Немає кроків за обраними параметрами очищення.",
    slim_savings_txt: "Буде оброблено кроків: {n} · Звільниться {size} (~{tok} ток.)",
    slim_done: "Очищено: звільнено {size} (~{tok} ток.)",
    slim_total_tok: "Усього в контексті",
    slim_think_tok: "Thinking",
    slim_tool_tok: "Інструменти",
    tok_unit: "ток.",
    pin_chat: "Закріпити",
    unpin_chat: "Відкріпити",
    toast_pinned: "Чат закріплено",
    toast_unpinned: "Чат відкріплено",
    palette_tip: "Палітра команд (Ctrl+K)",
    palette_ph: "Знайти чат, змінити тему або виконати дію",
    palette_chats: "Діалоги",
    palette_actions: "Дії",
    palette_themes: "Теми оформлення",
    palette_empty: "Нічого не знайдено",
    palette_open_settings: "Відкрити налаштування",
    palette_toggle_fulltext: "Повнотекстовий пошук по всіх чатах",
    palette_toggle_select: "Режим вибору кількох чатів",
    palette_toggle_privacy: "Перемкнути режим приватності",
    palette_open_slim: "Оптимізація контексту та thinking",
    palette_open_generate: "Згенерувати діалог",
    gen_title: "Згенерувати діалог",
    gen_btn_open: "Згенерувати діалог",
    gen_step_setup: "Налаштування",
    gen_step_preview: "Перегляд",
    gen_free_badge: "Free",
    gen_prov_custom: "Свій API",
    gen_api_key_lbl: "API-ключ",
    gen_key_missing: "не задано",
    gen_key_optional: "необов'язковий локально",
    gen_key_env: "з {env}",
    gen_edit_key: "Змінити",
    gen_close_key: "Сховати",
    gen_refresh_models: "Оновити список моделей",
    gen_models_refresh_short: "Моделі",
    gen_base_url_lbl: "Base URL (OpenAI-сумісний)",
    gen_toggle_key_vis: "Показати або сховати ключ",
    gen_save_check: "Зберегти",
    gen_clear_key: "Видалити",
    gen_hint_openrouter: "Безкоштовні моделі (:free) і платні через єдиний ключ. Ключ зберігається локально:",
    gen_hint_deepseek: "Ключ зберігається локально і надсилається лише на https://api.deepseek.com:",
    gen_hint_custom: "Будь-який OpenAI-сумісний URL (Ollama, LM Studio, vLLM, Groq, Together тощо). Для localhost ключ не обов'язковий.",
    gen_model_lbl: "Модель",
    gen_free_only_btn: "Лише безкоштовні",
    gen_free_only_count: "Лише безкоштовні ({n})",
    gen_model_ph: "Оберіть або введіть ID моделі...",
    gen_model_list_aria: "Відкрити список моделей",
    gen_model_empty: "Нічого не знайдено. Можна ввести будь-який ID моделі вручну.",
    gen_effort_lbl: "Рівень роздумів (Effort)",
    gen_temp_lbl: "Температура",
    gen_context_mode_lbl: "Контекст проєкту",
    gen_context_mode_sub: "Прив'язка до папки на робочому столі або чисте спілкування на тему",
    gen_mode_folder: "З папкою",
    gen_mode_plain: "Без папки",
    gen_folder_ph: "Шлях до папки на робочому столі",
    gen_desktop_reset_tip: "Підставити робочий стіл",
    gen_desktop_short: "Desktop",
    gen_pick_folder_tip: "Обрати папку",
    gen_folder_hint: "За замовчуванням підставляється робочий стіл. Можна вказати будь-яку папку проєкту.",
    gen_topic_lbl: "Сценарій і тема діалогу",
    gen_topic_ph: "Опишіть, про що мало бути спілкування з ШІ: тема, задачі, тон, ключові кроки контексту...",
    gen_length_lbl: "Обсяг діалогу",
    gen_len_short: "Короткий",
    gen_len_medium: "Середній",
    gen_len_long: "Довгий",
    gen_len_custom: "Свій",
    gen_turns_lbl: "Обмінів (пар повідомлень):",
    gen_lang_lbl: "Мова діалогу",
    gen_lang_auto: "Авто (за описом)",
    gen_tools_lbl: "Додати кроки інструментів і thinking",
    gen_tools_hint: "Генерує реалістичні виклики інструментів (tool_use / tool_result) і блоки роздумів",
    gen_advanced_lbl: "Системний промпт і дод. налаштування",
    gen_custom_badge: "Змінено",
    gen_sys_template_lbl: "Системний промпт генератора",
    gen_reset_prompt: "Скинути",
    gen_sys_template_ph: "Інструкції для моделі-генератора...",
    gen_contract_summary: "Обов'язковий JSON-формат (додається автоматично)",
    gen_opt_title_lbl: "Назва чату (необов'язково)",
    gen_opt_title_ph: "Згенерується автоматично, якщо залишити порожнім",
    gen_sys_prompt_lbl: "Системний промпт усередині чату (необов'язково)",
    gen_sys_prompt_ph: "Внутрішні інструкції, які додадуться на початок збереженого чату",
    gen_target_lbl: "Цільовий майданчик для збереження",
    gen_error_title: "Помилка генерації",
    gen_save_failed: "Не вдалося зберегти діалог",
    gen_loading_title: "Генерація діалогу",
    gen_phase_connect: "Підключення до моделі",
    gen_phase_compose: "Генерація реплік діалогу",
    gen_phase_format: "Збірка та перевірка структури",
    gen_loading_meta: "{provider} · {model} · effort: {effort}",
    gen_run_btn: "Згенерувати",
    gen_back_btn: "Назад",
    gen_regen_btn: "Перегенерувати",
    gen_save_btn: "Зберегти в {prov}",
    gen_saving_btn: "Збереження...",
    gen_need_key: "Вкажіть API-ключ для {provider} перед генерацією.",
    gen_need_topic: "Опишіть тему або сценарій майбутнього діалогу.",
    gen_toast_models_ok: "Моделі {provider} оновлено ({n})",
    gen_toast_key_cleared: "API-ключ {provider} видалено",
    gen_toast_prompt_reset: "Системний промпт скинуто на стандартний",
    gen_toast_saved: "Діалог збережено в {prov}",
    gen_stat_turns: "ходів: {n}",
    gen_stat_msgs: "записів: {n}",
    gen_stat_tools: "інструментів: {n}",
    gen_stat_thinking: "thinking: {n}",
    gen_drafts_btn: "Збережені",
    gen_drafts_title: "Збережені генерації",
    gen_drafts_sub: "Кожен згенерований діалог зберігається автоматично і не зникає при закритті вікна.",
    gen_drafts_empty: "Збережених генерацій поки немає",
    gen_draft_open: "Відкрити",
    gen_draft_deleted: "Чернетку видалено",
    gen_resume_label: "Є згенерований діалог",
    gen_resume_btn: "Відкрити перегляд",
    jump_latest: "До останніх повідомлень",
    gen_role_user: "Користувач",
    gen_role_assistant: "Асистент",
    gen_role_system: "Системний промпт",
    gen_role_thinking: "Роздуми",
    gen_role_tool_use: "Інструмент: {name}",
    gen_role_tool_result: "Вивід: {name}",
    gen_cannot_delete_last: "У діалозі має залишитися хоча б одне повідомлення",
    welcome_sign_prefix: "з любов'ю від",
    welcome_sign_names: "quesada & k1ttyf <3",
    unlocker_default: "Цей діалог заблоковано. Хочете зняти блокування?",
    toast_reconnected: "З'єднання відновлено",
    toast_reconnecting: "Перепідключення",
    toast_id_copied: "ID скопійовано",
    toast_conv_deleted: "Діалог видалено",
    toast_undo: "Скасувати",
    toast_conv_restored: "Діалог відновлено",
    toast_empty_text: "Текст порожній",
    toast_unlocked: "Чат розблоковано",
    toast_codex_only: "Блокування підтримується для Codex",
    toast_enter_reason: "Вкажіть причину блокування",
    toast_locked: "Чат заблоковано",
    toast_step_deleted: "Крок видалено",
    toast_restored: "Відновлено",
    err_no_conn: "Немає з'єднання з сервером",
    err_conn_drop: "З'єднання розірвано",
    err_conn_lost: "З'єднання втрачено",
    err_server: "Помилка сервера",
    err_timeout: "Таймаут операції: {op}",
    err_op: "Помилка операції",
    phase_running: "Виконання",
    phase_start: "Підготовка",
    phase_backup: "Резервна копія",
    phase_cut: "Видалення",
    phase_edit: "Збереження",
    phase_lock: "Блокування",
    phase_unlock: "Розблокування",
    phase_restore: "Відновлення",
    phase_leak: "Перевірка слідів",
    phase_read: "Читання історії",
    phase_write: "Запис діалогу",
    phase_done: "Готово",
    import_k1tty: "Імпорт .k1tty",
    import_short: "Імпорт",
    export_k1tty: "Експорт .k1tty",
    convert_chat: "Конвертувати",
    convert_title: "Конвертувати чат",
    compression_preset: "Стиснення",
    preset_fast: "Швидкий",
    preset_balanced: "Баланс",
    preset_ultra: "Ультра",
    include_service_steps: "Додати службові кроки",
    export_btn: "Експортувати",
    exporting: "Пакування",
    export_ready: "Архів .k1tty готовий",
    download_again: "Завантажити ще раз",
    target_provider: "Цільове середовище",
    chat_title_lbl: "Назва чату",
    convert_btn: "Конвертувати",
    converting: "Конвертація",
    toast_converted: "Чат конвертовано в {prov}",
    drop_k1tty_hint: "Оберіть або перетягніть файл .k1tty",
    import_btn: "Імпортувати",
    importing: "Імпорт",
    toast_imported: "Чат імпортовано в {prov}",
    import_failed: "Не вдалося імпортувати чат",
    inspecting: "Перевірка архіву",
    pack_entries: "записів",
    pack_saved: "стиснення",
    pack_time: "мс",
    inspect_bk: "Дослідити",
    bk_research_banner: "Режим дослідження копії · Лише читання",
    exit_research: "Вийти",
    delete_all_backups: "Видалити всі копії",
    delete_all_bk_title: "Видалити всі резервні копії",
    delete_all_bk_warn: "Усі резервні копії з усіх сховищ буде безповоротно видалено:",
    delete_all_confirm: "Видалити все",
    deleting_all: "Очищення",
    bk_count_lbl: "{n} коп.",
    bk_total_lbl: "Разом до видалення",
    toast_bk_deleted: "Копію видалено · звільнено {size}",
    toast_all_bk_deleted: "Видалено {n} копій · звільнено {size}",
    subagent_tag: "Субагент",
    subagent_child_tag: "Дочірній чат",
    subagent_linked_to: "Прив'язаний до чату:",
    subagent_open_parent: "Відкрити чат",
    subagent_list_label: "Вкладені чати ({n})",
    subagent_show_list: "Показати",
    subagent_hide_list: "Сховати",
    subagent_toggle_tree: "Показати вкладені чати",
    subagent_count_badge: "{n} субаг.",
    bk_cleanup_done: "Очищення резервних копій завершено",
    bk_deleted_count: "Видалено копій",
    bk_freed_space: "Звільнено",
    u_b: "Б",
    u_kb: "КБ",
    u_mb: "МБ",
    u_gb: "ГБ",
    u_steps: "кр.",
    u_files: "ф.",
    date_locale: "uk-UA",
  },
  en: {
    msg_select_btn: "Select",
    edit_unsaved: "Modified",
    edit_tab_write: "Editor",
    edit_tab_preview: "Preview",
    edit_tab_diff: "Diff",
    edit_find_tip: "Find & replace (Ctrl+F)",
    edit_find_ph: "Find...",
    edit_replace_ph: "Replace with...",
    edit_replace_one: "Replace",
    edit_replace_all: "All",
    edit_diff_empty: "No changes yet",
    edit_replaced_all: "Replaced {n} matches",
    msg_sel_cat_tools: "Tools",
    msg_sel_cat_thinking: "Thinking",
    msg_sel_cat_errors: "Errors",
    bk_search_ph: "Filter by chat title or operation...",
    bk_op_edit: "Edit",
    bk_op_batch_del: "Batch delete",
    bk_op_del: "Delete",
    bk_op_cut: "Trim",
    bk_op_del_conv: "Delete chat",
    bk_op_slim: "Optimize",
    bk_op_notice: "Notices",
    bk_op_lock: "Lock",
    bk_op_restore: "Pre-restore",
    bk_no_matches: "No matching backups",
    inspector_title: "Inspector",
    inspector_tip: "Chat inspector (status, context & tools)",
    inspector_status: "Environment status",
    inspector_context: "Context",
    inspector_tools: "Actions",
    inspector_details: "Dialogue details",
    slim_btn_label: "Optimize context",
    insp_meta_env: "Environment",
    insp_meta_size: "Size",
    insp_meta_updated: "Updated",
    insp_meta_project: "Project",
    insp_meta_id: "Session ID",
    edit_revert_tip: "Revert to original",
    edit_expand_tip: "Expand window",
    edit_shrink_tip: "Normal size",
    edit_discard_prompt: "You have unsaved changes. Close without saving?",
    edit_stay: "Keep editing",
    edit_discard_close: "Discard & close",
    edit_save_hint: "Ctrl+Enter: save",
    edit_stats: "{chars} chars · {lines} lines · ~{tok} tok",
    edit_preview_empty: "Nothing to preview",
    msg_select_tip: "Select messages for batch deletion",
    msg_sel_selected: "selected",
    msg_sel_range_hint: "Drag box or Shift+click",
    msg_sel_all: "Select visible",
    msg_sel_none: "Deselect all",
    msg_sel_clear: "Clear",
    msg_sel_delete: "Delete ({n})",
    msg_sel_confirm: "Delete {n}?",
    msg_del_preparing: "Preparing ({n})...",
    msg_del_progress: "Deleted {done} of {total}",
    msg_del_in_chat: "in \"{title}\"",
    msg_del_phase_backup: "Backup",
    msg_del_phase_write: "Writing",
    msg_del_phase_removing: "Removing",
    msg_del_phase_done: "Done",
    toast_batch_deleted: "Deleted {n} messages",
    notices_btn: "Notices",
    notices_title: "System notices",
    notices_type: "Notice type",
    notices_text: "Notice text",
    notices_text_ph: "Enter the notice text",
    notices_extra: "Additional text",
    notices_extra_ph: "Optional text to add to the notice",
    notices_append_hint: "The notice will be added at the end of the conversation.",
    notices_info: "Information",
    notices_notice: "Notice",
    notices_suggestion: "Suggestion",
    notices_warning: "Warning",
    notices_safety_classifier: "Safety Classifier template",
    notices_safety_label: "Safety Classifier notice",
    notices_count: "Notices in this conversation: {n}",
    notices_none: "No notices in this conversation",
    notices_delete_hint: "Removal covers the whole conversation, including notices that have not loaded yet.",
    notices_delete_all: "Delete all",
    notices_add: "Add notice",
    notices_adding: "Adding",
    notices_added: "Notice added",
    notices_deleted: "Notices removed: {n}",
    notices_loading: "Reading notices…",
    notices_enter_text: "Enter the notice text",
    tasks_btn: "Tasks",
    tasks_title: "Task list",
    tasks_empty: "No tasks yet. Add an item below or paste multiple lines.",
    tasks_add_ph: "New task or paste multiple lines...",
    tasks_add_btn: "Add",
    tasks_mode_lbl: "Save mode",
    tasks_mode_append: "Append new",
    tasks_mode_update: "Update latest",
    tasks_save: "Save",
    tasks_saving: "Saving",
    tasks_saved: "Task list saved",
    tasks_status_pending: "Pending",
    tasks_status_in_progress: "In progress",
    tasks_status_completed: "Completed",
    tasks_hint_new: "A new task plan will be appended to the end of the conversation.",
    tasks_hint_existing: "You can update the latest task entry or append a new one.",
    tasks_progress: "{done} of {total} completed",
    tasks_need_one: "Add at least one task with text.",
    tasks_move_up: "Move up",
    tasks_move_down: "Move down",
    tasks_remove: "Remove task",
    tasks_loading: "Loading task list...",
    tasks_source_update_plan: "UpdatePlan",
    tasks_source_todo_write: "TodoWrite",
    window_minimize: "Minimize",
    window_maximize: "Maximize",
    window_restore: "Restore",
    window_close: "Close",

    all: "All",
    search: "Search",
    clear: "Clear",
    overview: "Overview",
    overview_tip: "Storage overview",
    ov_title: "Local archive",
    ov_sub: "Antigravity, Antigravity CLI, Codex, Claude, and OpenCode dialogues on this disk",
    backups: "Backups",
    backups_short: "Backups",
    dialog_backups: "Dialogue backups",
    refresh: "Refresh",
    hide_sidebar: "Hide sidebar",
    show_sidebar: "Show sidebar",
    tg_channel: "Telegram channel",
    cat_toggle: "Cursor cat",
    about: "About K1tty Tools",
    privacy_tip: "Hide dialogue titles",
    privacy_on_tip: "Show dialogue titles",
    winter_tip: "Enable winter theme",
    winter_on_tip: "Disable winter theme",
    toast_winter_on: "Winter theme enabled",
    toast_winter_off: "Winter theme disabled",
    service: "Service",
    service_tip: "Commands, outputs, and reasoning",
    lock: "Lock",
    unlock: "Unlock",
    lock_tip: "Lock chat",
    unlock_tip: "Unlock chat",
    storages: "Storages",
    recent: "Recent",
    stat_dialogs: "Total dialogues",
    stat_storages: "{a} of {b} storages",
    stat_disk: "Disk usage",
    stat_largest: "largest: {v}",
    stat_no_files: "no files",
    stat_procs: "Active processes",
    stat_backups: "Backups",
    stat_backups_sub: "{n} copies",
    stat_backups_empty: "no backups",
    ov_backups_title: "Backups",
    auto_backup: "Automatic backups",
    auto_backup_hint: "Before editing or deleting",
    auto_backup_tip: "Automatically create a backup before editing or deleting",
    toast_autobk_on: "Auto-backup enabled",
    toast_autobk_off: "Auto-backup disabled: edits will not use extra disk space",
    explore: "Explore",
    clean_all: "Clean all",
    disk_chats: "Dialogues",
    disk_backups: "Backups",
    disk_total: "Total: {v}",
    bk_none_short: "no backups",
    rep_status: "Status",
    rep_ok: "Completed",
    rep_integrity: "Integrity check",
    rep_backup: "Backup",
    rep_backup_off: "Skipped (auto-backup off)",
    rep_dialog: "Dialogue",
    rep_step: "Position",
    rep_removed: "Removed",
    rep_freed: "Freed",
    rep_patched: "Modified records",
    rep_turns: "Updated turns",
    rep_files_removed: "Removed files",
    rep_copy_path: "Copy path",
    rep_path_copied: "Path copied",
    reveal_in_explorer: "Reveal in Explorer",
    reveal_desktop_only: "Opening files is available in the desktop app",
    tm_copy: "Copy",
    tm_cut: "Cut",
    tm_copy_tex: "Copy formula (TeX)",
    tm_copy_code: "Copy code",
    tm_copy_link: "Copy link",
    tm_copy_path: "Copy path",
    tm_copy_cell: "Copy cell",
    tm_copy_table: "Copy table (Markdown)",
    tm_copy_msg: "Copy message (Markdown)",
    tm_select_msg: "Select message",
    tm_select_all: "Select all",
    tm_copied: "Copied",
    stat_busy_files: "files locked",
    stat_no_procs: "no running apps",
    recent_of: "{a} of {b}",
    no_dialogs: "No dialogues",
    no_dialogs_yet: "No dialogues yet",
    no_messages: "No messages",
    no_backups: "No backups yet",
    no_preview: "No entries to preview",
    status_ready: "Ready",
    status_not_found: "Not found",
    status_busy: "Files locked",
    status_active: "Active",
    status_ro: "Read only",
    pill_running: "{name} open",
    pill_blocked: "{name} locked",
    pill_live_unlocked: "Live Unlock",
    pill_auto_hub: "Auto Hub",
    auto_restart_hub: "Auto-restart Antigravity Hub",
    auto_restart_hub_hint: "Auto-unlock DB and reload Hub after saving",
    running_guard_banner: "Dialogue file is in use by {name} · Close the dialogue or app to edit",
    running_guard_unlock_banner: "Dialogue file is in use by {name} · Unlock DB for WAL editing or enable auto-restart Hub",
    live_unlocked_banner: "Live Unlock active · WAL writes to {name} DB enabled. Reopen the chat or restart Hub to reload changes",
    auto_hub_banner: "Auto-restart Hub enabled · {name} DB unlocked, language_server will reload automatically after saving",
    auto_hub_on_btn: "Auto-restart Hub",
    auto_hub_off_btn: "Disable auto-restart",
    toast_autohub_on: "Antigravity Hub auto-restart enabled (auto-unlock DB + reload after edit)",
    toast_autohub_off: "Antigravity Hub auto-restart disabled",
    unlock_db_btn: "Unlock DB",
    relock_db_btn: "Relock",
    restart_hub_btn: "Restart Hub",
    unlocking_db: "Unlocking...",
    restarting_hub: "Restarting Hub...",
    toast_db_unlocked: "DB unlocked (Live Unlock · WAL)",
    toast_db_relocked: "Presence lock guard restored",
    toast_hub_restarted: "{name} Hub restarted (PID: {pids})",
    toast_hub_not_found: "No running {name} Hub process found",
    toast_close_app_first: "File is in use by {name} · Close the dialogue or app first",
    actions: "Actions",
    open: "Open",
    copy_id: "Copy ID",
    lock_chat: "Lock chat",
    delete_conv: "Delete dialogue",
    confirm_delete: "Confirm delete",
    confirm: "Confirm",
    edit: "Edit",
    delete: "Delete",
    cut_above: "Above",
    cut_below: "Trim",
    cut_head_title: "Delete everything above",
    cut_tail_title: "Trim after",
    cut: "Trim",
    cancel: "Cancel",
    save: "Save",
    saving: "Saving",
    deleting: "Deleting",
    loading: "Loading",
    restoring: "Restoring",
    restore: "Restore",
    close: "Close",
    done: "Done",
    saved: "Saved",
    yes: "Yes",
    no: "No",
    unlocking: "Unlocking",
    locking: "Locking",
    lock_modal_title: "Lock chat",
    lock_reason_lbl: "Error message",
    lock_reason_ph: "Block reason",
    lock_code_lbl: "Policy code",
    lock_apply: "Lock",
    custom_reason: "Custom reason",
    scroll_bottom: "Bottom",
    start_line: "Start of dialogue",
    load_more: "Earlier messages",
    you: "You",
    tool: "Tool",
    system: "System",
    error: "Error",
    empty: "Empty",
    transcript_only: "transcript only",
    show_more: "Show full",
    expand_full_btn: "Show full ({size})",
    loading_full_btn: "Loading...",
    truncated_notice: "Showing preview of large message",
    collapse: "Collapse",
    copy: "Copy",
    copied: "Copied",
    stats_items: "entries",
    stats_lines: "lines",
    stats_size: "size",
    calc: "calculating",
    backup_note: "Backup:",
    leaks_found: "Leaks found ({n}):",
    leaks_none: "No traces of removed text found",
    welcome_title: "Welcome to K1tty Tools",
    welcome_desc: "Edit and clean chats, lift locks, and roll back history in a couple clicks",
    welcome_lang_label: "Interface language",
    welcome_skip: "Skip",
    welcome_choose_look: "Choose your look",
    welcome_choose_look_sub: "Classic themes and cozy pixel-art cat presets",
    welcome_back: "Back",
    welcome_start: "Get Started",
    continue: "Continue",
    select_chats_tip: "Select multiple chats",
    select_chats: "Select multiple",
    select_all: "Select all",
    deselect_all: "Clear",
    selected_n: "Selected: {n}",
    export_short: "Export",
    batch_exported: "Exported chats: {n}",
    batch_deleted: "Deleted chats: {n}",
    batch_skipped_locked: "Skipped locked chats: {n}",
    fulltext_search_tip: "Full-text search inside message contents",
    fulltext_searching: "Searching message contents…",
    fulltext_hint: "Type at least 2 characters to search inside chats",
    fulltext_hits: "matches: {n}",
    find_in_chat_tip: "Find in chat (Ctrl+F)",
    find_in_chat_ph: "Search entire conversation",
    prev_match: "Previous match",
    next_match: "Next match",
    find_no_matches: "No matches",
    find_whole_word: "Whole word",
    slim_tip: "Strip thinking and heavy tool outputs",
    slim_title: "Context optimizer",
    slim_opt_thinking: "Remove thinking / reasoning blocks",
    slim_opt_tools: "Trim heavy tool outputs",
    slim_threshold_lbl: "Output size threshold",
    slim_heaviest_lbl: "Heaviest steps",
    slim_apply: "Clean",
    slim_unsupported: "Context size stats are available; stripping thinking and heavy outputs is supported for Claude, Codex, and OpenCode.",
    slim_nothing: "No steps match the selected cleanup options.",
    slim_savings_txt: "Steps affected: {n} · Savings {size} (~{tok} tok)",
    slim_done: "Cleaned: freed {size} (~{tok} tok)",
    slim_total_tok: "Total context",
    slim_think_tok: "Thinking",
    slim_tool_tok: "Tools",
    tok_unit: "tok",
    pin_chat: "Pin to top",
    unpin_chat: "Unpin",
    toast_pinned: "Chat pinned",
    toast_unpinned: "Chat unpinned",
    palette_tip: "Command palette (Ctrl+K)",
    palette_ph: "Jump to a chat, switch theme, or run an action",
    palette_chats: "Conversations",
    palette_actions: "Actions",
    palette_themes: "Themes",
    palette_empty: "Nothing found",
    palette_open_settings: "Open settings",
    palette_toggle_fulltext: "Toggle full-text search across chats",
    palette_toggle_select: "Toggle multi-select mode",
    palette_toggle_privacy: "Toggle privacy mode",
    palette_open_slim: "Optimize context and thinking",
    palette_open_generate: "Generate dialogue",
    gen_title: "Generate dialogue",
    gen_btn_open: "Generate dialogue",
    gen_step_setup: "Setup",
    gen_step_preview: "Preview",
    gen_free_badge: "Free",
    gen_prov_custom: "Custom API",
    gen_api_key_lbl: "API Key",
    gen_key_missing: "not configured",
    gen_key_optional: "optional locally",
    gen_key_env: "from {env}",
    gen_edit_key: "Edit",
    gen_close_key: "Hide",
    gen_refresh_models: "Refresh model list",
    gen_models_refresh_short: "Models",
    gen_base_url_lbl: "Base URL (OpenAI-compatible)",
    gen_toggle_key_vis: "Toggle API key visibility",
    gen_save_check: "Save",
    gen_clear_key: "Remove",
    gen_hint_openrouter: "Access free (:free) and paid models with one key. Stored locally:",
    gen_hint_deepseek: "Stored locally and sent only to https://api.deepseek.com:",
    gen_hint_custom: "Any OpenAI-compatible URL (Ollama, LM Studio, vLLM, Groq, Together, etc.). Localhost keys are optional.",
    gen_model_lbl: "Model",
    gen_free_only_btn: "Free only",
    gen_free_only_count: "Free only ({n})",
    gen_model_ph: "Choose or type a model ID...",
    gen_model_list_aria: "Open model list",
    gen_model_empty: "No matching models. You can type any custom model ID directly.",
    gen_effort_lbl: "Reasoning effort",
    gen_temp_lbl: "Temperature",
    gen_context_mode_lbl: "Project context",
    gen_context_mode_sub: "Attach a Desktop folder or keep it a pure topical chat",
    gen_mode_folder: "With folder",
    gen_mode_plain: "Topic only",
    gen_folder_ph: "Path to folder on Desktop",
    gen_desktop_reset_tip: "Reset to Desktop path",
    gen_desktop_short: "Desktop",
    gen_pick_folder_tip: "Pick folder",
    gen_folder_hint: "Pre-filled with your Desktop path by default. You can enter any project path.",
    gen_topic_lbl: "Dialogue scenario and topic",
    gen_topic_ph: "Describe what the AI conversation should cover: topic, goals, tone, key context steps...",
    gen_length_lbl: "Dialogue length",
    gen_len_short: "Short",
    gen_len_medium: "Medium",
    gen_len_long: "Long",
    gen_len_custom: "Custom",
    gen_turns_lbl: "Exchanges (pairs):",
    gen_lang_lbl: "Dialogue language",
    gen_lang_auto: "Auto (match prompt)",
    gen_tools_lbl: "Include tool calls and thinking",
    gen_tools_hint: "Generates synthetic tool steps (tool_use / tool_result) and thinking blocks",
    gen_advanced_lbl: "System prompt & advanced",
    gen_custom_badge: "Custom",
    gen_sys_template_lbl: "Generator system prompt",
    gen_reset_prompt: "Reset to default",
    gen_sys_template_ph: "Instructions for the dialogue generator model...",
    gen_contract_summary: "Mandatory JSON format (always appended automatically)",
    gen_opt_title_lbl: "Chat title (optional)",
    gen_opt_title_ph: "Auto-generated if left blank",
    gen_sys_prompt_lbl: "Initial chat system prompt (optional)",
    gen_sys_prompt_ph: "Internal instructions prepended inside the saved chat",
    gen_target_lbl: "Target environment",
    gen_error_title: "Generation failed",
    gen_save_failed: "Failed to save dialogue",
    gen_loading_title: "Generating dialogue",
    gen_phase_connect: "Connecting to model",
    gen_phase_compose: "Writing dialogue turns",
    gen_phase_format: "Structuring transcript",
    gen_loading_meta: "{provider} · {model} · effort: {effort}",
    gen_run_btn: "Generate",
    gen_back_btn: "Back",
    gen_regen_btn: "Regenerate",
    gen_save_btn: "Save to {prov}",
    gen_saving_btn: "Saving...",
    gen_need_key: "Enter an API key for {provider} before generating.",
    gen_need_topic: "Describe the topic or scenario for the dialogue.",
    gen_toast_models_ok: "{provider} models updated ({n})",
    gen_toast_key_cleared: "{provider} API key removed",
    gen_toast_prompt_reset: "Generator system prompt reset to default",
    gen_toast_saved: "Dialogue saved to {prov}",
    gen_stat_turns: "turns: {n}",
    gen_stat_msgs: "entries: {n}",
    gen_stat_tools: "tools: {n}",
    gen_stat_thinking: "thinking: {n}",
    gen_drafts_btn: "Saved",
    gen_drafts_title: "Saved generations",
    gen_drafts_sub: "Every generated dialogue is archived automatically so accidental closes never lose your work.",
    gen_drafts_empty: "No saved generations yet",
    gen_draft_open: "Open",
    gen_draft_deleted: "Draft removed",
    gen_resume_label: "Generated dialogue ready",
    gen_resume_btn: "Open preview",
    jump_latest: "Jump to latest",
    gen_role_user: "User",
    gen_role_assistant: "Assistant",
    gen_role_system: "System prompt",
    gen_role_thinking: "Thinking",
    gen_role_tool_use: "Tool: {name}",
    gen_role_tool_result: "Output: {name}",
    gen_cannot_delete_last: "At least one message must remain in the dialogue",
    welcome_sign_prefix: "with love from",
    welcome_sign_names: "quesada & k1ttyf <3",
    unlocker_default: "This dialogue is locked. Do you want to unlock it?",
    toast_reconnected: "Connection restored",
    toast_reconnecting: "Reconnecting",
    toast_id_copied: "ID copied",
    toast_conv_deleted: "Dialogue deleted",
    toast_undo: "Undo",
    toast_conv_restored: "Dialogue restored",
    toast_empty_text: "Text is empty",
    toast_unlocked: "Chat unlocked",
    toast_codex_only: "Locking is supported for Codex",
    toast_enter_reason: "Enter a block reason",
    toast_locked: "Chat locked",
    toast_step_deleted: "Step deleted",
    toast_restored: "Restored",
    err_no_conn: "Not connected to server",
    err_conn_drop: "Connection closed",
    err_conn_lost: "Connection lost",
    err_server: "Server error",
    err_timeout: "Operation timeout: {op}",
    err_op: "Operation failed",
    phase_running: "Running",
    phase_start: "Preparing",
    phase_backup: "Creating backup",
    phase_cut: "Removing",
    phase_edit: "Saving",
    phase_lock: "Locking",
    phase_unlock: "Unlocking",
    phase_restore: "Restoring",
    phase_leak: "Checking traces",
    phase_read: "Reading history",
    phase_write: "Writing dialogue",
    phase_done: "Done",
    import_k1tty: "Import .k1tty",
    import_short: "Import",
    export_k1tty: "Export .k1tty",
    convert_chat: "Convert",
    convert_title: "Convert chat",
    compression_preset: "Compression",
    preset_fast: "Fast",
    preset_balanced: "Balanced",
    preset_ultra: "Ultra",
    include_service_steps: "Include service steps",
    export_btn: "Export",
    exporting: "Packing",
    export_ready: ".k1tty archive ready",
    download_again: "Download again",
    target_provider: "Target environment",
    chat_title_lbl: "Chat title",
    convert_btn: "Convert",
    converting: "Converting",
    toast_converted: "Chat converted to {prov}",
    drop_k1tty_hint: "Choose or drop a .k1tty file",
    import_btn: "Import",
    importing: "Importing",
    toast_imported: "Chat imported into {prov}",
    import_failed: "Could not import the chat",
    inspecting: "Inspecting archive",
    pack_entries: "entries",
    pack_saved: "saved",
    pack_time: "ms",
    inspect_bk: "Inspect",
    bk_research_banner: "Backup research mode · Read only",
    exit_research: "Exit",
    delete_all_backups: "Delete all backups",
    delete_all_bk_title: "Delete all backups",
    delete_all_bk_warn: "All backups across all storages will be permanently deleted:",
    delete_all_confirm: "Delete all",
    deleting_all: "Cleaning",
    bk_count_lbl: "{n} bk.",
    bk_total_lbl: "Total to delete",
    toast_bk_deleted: "Backup deleted · freed {size}",
    toast_all_bk_deleted: "Deleted {n} backups · freed {size}",
    subagent_tag: "Subagent",
    subagent_child_tag: "Child chat",
    subagent_linked_to: "Linked to chat:",
    subagent_open_parent: "Open parent",
    subagent_list_label: "Nested chats ({n})",
    subagent_show_list: "Show",
    subagent_hide_list: "Hide",
    subagent_toggle_tree: "Toggle nested chats",
    subagent_count_badge: "{n} sub",
    bk_cleanup_done: "Backup cleanup complete",
    bk_deleted_count: "Backups deleted",
    bk_freed_space: "Space freed",
    u_b: "B",
    u_kb: "KB",
    u_mb: "MB",
    u_gb: "GB",
    u_steps: "st.",
    u_files: "f.",
    date_locale: "en-GB",
  },
};

const LANG_KEY = "k1tty_lang";
const PRIVACY_KEY = "k1tty_privacy";

let CUR_LANG = "en";
try {
  const savedLang = localStorage.getItem(LANG_KEY);
  if (savedLang && I18N[savedLang]) CUR_LANG = savedLang;
} catch {}

let PRIVACY_ON = false;
try {
  PRIVACY_ON = localStorage.getItem(PRIVACY_KEY) === "1";
} catch {}

function t(key, vars = null) {
  const dict = I18N[CUR_LANG] || I18N.ru;
  let str = dict[key] ?? I18N.ru[key] ?? key;
  if (vars) {
    for (const [k, v] of Object.entries(vars)) {
      str = str.replaceAll("{" + k + "}", String(v));
    }
  }
  return str;
}

function localizeBadge(badge) {
  if (!badge) return "";
  if (CUR_LANG === "ru") return badge;
  return String(badge)
    .replace(/\s*ш\.(?=\s|$)/, " " + t("u_steps"))
    .replace(/\s*ф\.(?=\s|$)/, " " + t("u_files"));
}

function localizeKind(kind) {
  if (!kind || CUR_LANG === "ru") return kind || t("edit");
  const mapUk = {
    "Вы": "Ви",
    "Пользователь": "Користувач",
    "Ассистент": "Асистент",
    "Прочее": "Інше",
    "Запись": "Запис",
    "Служебная запись": "Службовий запис",
    "Ход прерван": "Хід перервано",
    "вывод": "вивід",
    "reasoning": "Міркування",
    "Сообщение пользователя": "Повідомлення користувача",
    "Ответ Antigravity": "Відповідь Antigravity",
    "Ответ Antigravity CLI": "Відповідь Antigravity CLI",
    "Ответ Codex": "Відповідь Codex",
    "Ответ Claude": "Відповідь Claude",
    "Ответ OpenCode": "Відповідь OpenCode",
    "Системное сообщение": "Системне повідомлення",
    "Служебное сообщение": "Службове повідомлення",
    "Компакция": "Компакція",
    "Компакция (сводка)": "Компакція (зведення)",
    "Системное уведомление": "Системне сповіщення",
    "Уведомление безопасности (Safeguard)": "Сповіщення безпеки (Safeguard)",
    "Уведомление безопасности (Safety Classifier)": "Сповіщення безпеки (Safety Classifier)",
    "Системная команда / контекст": "Системна команда / контекст",
    "Локальная команда": "Локальна команда",
    "Системная заметка (Meta)": "Системна нотатка (Meta)",
    "Сообщение агента (Peer)": "Повідомлення агента (Peer)",
    "Отчёт субагента": "Звіт субагента",
    "Вы (в ходе ответа)": "Ви (під час відповіді)",
    "Уведомление задачи": "Сповіщення задачі",
    "Контекст хука / сессии": "Контекст хука / сесії",
    "Системное напоминание": "Системне нагадування",
    "Инструкции (MEMORY / CLAUDE.md)": "Інструкції (MEMORY / CLAUDE.md)",
    "Файл плана": "Файл плану",
    "Режим плана": "Режим плану",
    "Выход из режима плана": "Вихід з режиму плану",
    "Системный промпт (snapshot)": "Системний промпт (snapshot)",
    "Скиллы": "Скіли",
    "Контекст сессии": "Контекст сесії",
    "Ошибка API Claude": "Помилка API Claude",
    "Системный промпт (base_instructions)": "Системний промпт (base_instructions)",
    "Компакция (Codex)": "Компакція (Codex)",
    "Настройки модели": "Налаштування моделі",
    "Уведомление Claude (Notice)": "Сповіщення Claude (Notice)",
    "Информация Claude": "Інформація Claude",
    "Рекомендация Claude": "Рекомендація Claude",
    "Предупреждение Claude": "Попередження Claude",
    "Размышления (thinking)": "Міркування (thinking)",
    "Размышления модели (thinking)": "Міркування моделі (thinking)",
    "Вывод инструмента (tool_result)": "Вивід інструменту (tool_result)",
    "Сообщение об ошибке": "Повідомлення про помилку",
    "Ошибка OpenCode": "Помилка OpenCode",
    "Вывод инструмента": "Вивід інструменту",
    "Размышления": "Міркування",
    "Инструмент": "Інструмент",
    "Система": "Система",
  };
  const mapEn = {
    "Вы": "You",
    "Пользователь": "User",
    "Ассистент": "Assistant",
    "Прочее": "Other",
    "Запись": "Entry",
    "Служебная запись": "Service entry",
    "Ход прерван": "Turn aborted",
    "вывод": "output",
    "reasoning": "Reasoning",
    "Сообщение пользователя": "User message",
    "Ответ Antigravity": "Antigravity reply",
    "Ответ Antigravity CLI": "Antigravity CLI reply",
    "Ответ Codex": "Codex reply",
    "Ответ Claude": "Claude reply",
    "Ответ OpenCode": "OpenCode reply",
    "Системное сообщение": "System message",
    "Служебное сообщение": "Service message",
    "Компакция": "Compaction",
    "Компакция (сводка)": "Compaction summary",
    "Системное уведомление": "System notice",
    "Уведомление безопасности (Safeguard)": "Safety notice (Safeguard)",
    "Уведомление безопасности (Safety Classifier)": "Safety Classifier notice",
    "Системная команда / контекст": "System command / context",
    "Локальная команда": "Local command",
    "Системная заметка (Meta)": "System note (Meta)",
    "Сообщение агента (Peer)": "Agent message (Peer)",
    "Отчёт субагента": "Report from subagent",
    "Вы (в ходе ответа)": "You (mid-turn)",
    "Уведомление задачи": "Task notification",
    "Контекст хука / сессии": "Hook / session context",
    "Системное напоминание": "System reminder",
    "Инструкции (MEMORY / CLAUDE.md)": "Instructions (MEMORY / CLAUDE.md)",
    "Файл плана": "Plan file",
    "Режим плана": "Plan mode",
    "Выход из режима плана": "Exit plan mode",
    "Системный промпт (snapshot)": "System prompt (snapshot)",
    "Скиллы": "Skills",
    "Контекст сессии": "Session context",
    "Ошибка API Claude": "Claude API error",
    "Системный промпт (base_instructions)": "System prompt (base_instructions)",
    "Компакция (Codex)": "Compaction (Codex)",
    "Настройки модели": "Model settings",
    "Уведомление Claude (Notice)": "Claude notice",
    "Информация Claude": "Claude info",
    "Рекомендация Claude": "Claude suggestion",
    "Предупреждение Claude": "Claude warning",
    "Размышления (thinking)": "Reasoning (thinking)",
    "Размышления модели (thinking)": "Model reasoning (thinking)",
    "Вывод инструмента (tool_result)": "Tool output (tool_result)",
    "Сообщение об ошибке": "Error message",
    "Ошибка OpenCode": "OpenCode error",
    "Вывод инструмента": "Tool output",
    "Размышления": "Reasoning",
    "Инструмент": "Tool",
    "Система": "System",
  };
  const m = CUR_LANG === "uk" ? mapUk : mapEn;
  if (m[kind]) return m[kind];
  if (kind.startsWith("Отчёт субагента (")) {
    return (CUR_LANG === "uk" ? "Звіт субагента (" : "Report from subagent (") + kind.slice("Отчёт субагента (".length);
  }
  if (kind.startsWith("Сообщение агента (")) {
    return (CUR_LANG === "uk" ? "Повідомлення агента (" : "Agent message (") + kind.slice("Сообщение агента (".length);
  }
  if (kind.startsWith("Инструмент: ")) {
    return t("tool") + ": " + kind.slice("Инструмент: ".length);
  }
  if (kind.startsWith("Вывод инструмента: ")) {
    return (CUR_LANG === "uk" ? "Вивід інструменту: " : "Tool output: ") + kind.slice("Вывод инструмента: ".length);
  }
  return kind;
}

function localizeProviderNote(st) {
  const raw = (st.note || "").replace(/\.$/, "");
  if (CUR_LANG === "ru") return raw;
  const procs = Array.isArray(st.running) && st.running.length
    ? st.running.map((x) => x.split(" (")[0]).filter((v, i, a) => a.indexOf(v) === i).join(", ")
    : "";
  if (!st.available) {
    return CUR_LANG === "uk" ? `Каталог не знайдено: ${st.appdata}` : `Directory not found: ${st.appdata}`;
  }
  if (st.blocked) {
    return CUR_LANG === "uk"
      ? `Файли зайняті (${procs || st.name}). Закрийте застосунок для редагування`
      : `Files locked (${procs || st.name}). Close the app before editing`;
  }
  if (procs) {
    return CUR_LANG === "uk"
      ? `Запущено: ${procs}. Файли доступні, перевідкрийте діалог після змін`
      : `Running: ${procs}. Files available, reopen thread after editing`;
  }
  if (!st.writable) {
    return CUR_LANG === "uk" ? "Доступний лише режим читання" : "Read-only mode";
  }
  return CUR_LANG === "uk" ? "Файли вільні" : "Files ready";
}

function localizeRawLabel(lbl) {
  if (!lbl || CUR_LANG === "ru") return lbl || t("stats_lines");
  if (CUR_LANG === "uk") {
    return String(lbl)
      .replace("строк rollout", "рядків rollout")
      .replace("строк JSONL", "рядків JSONL")
      .replace("шагов в БД", "кроків у БД")
      .replace("сообщений в БД", "повідомлень у БД")
      .replace("строк", "рядків");
  }
  return String(lbl)
    .replace("строк rollout", "rollout lines")
    .replace("строк JSONL", "JSONL lines")
    .replace("шагов в БД", "steps in DB")
    .replace("сообщений в БД", "messages in DB")
    .replace("строк", "lines");
}

function localizeUnlockerPrompt(info) {
  if (CUR_LANG === "ru") return info.prompt || t("unlocker_default");
  const cat = info.category || "";
  if (CUR_LANG === "uk") {
    if (cat.includes("Safety Guard")) return "Цей діалог заблоковано системою безпеки (Safety Guard). Хочете зняти блокування?";
    if (cat.includes("Cyber Policy")) return "Цей діалог заблоковано політикою безпеки (Cyber Policy). Хочете зняти блокування?";
    if (cat.includes("лимит") || (info.code || "").includes("Limit")) return "Досягнуто ліміту запитів у цьому діалозі. Хочете прибрати помилку з історії?";
    return t("unlocker_default");
  }
  if (cat.includes("Safety Guard")) return "This dialogue was blocked by Safety Guard. Do you want to unlock it?";
  if (cat.includes("Cyber Policy")) return "This dialogue was blocked by Cyber Policy. Do you want to unlock it?";
  if (cat.includes("лимит") || (info.code || "").includes("Limit")) return "Usage limit reached in this dialogue. Do you want to clear the error?";
  return t("unlocker_default");
}

function localizeUnlockerCategory(cat) {
  if (!cat || CUR_LANG === "ru") return cat || "";
  if (CUR_LANG === "uk") {
    return String(cat)
      .replace("Блокировка", "Блокування")
      .replace("Ошибка", "Помилка")
      .replace("Ограничение", "Обмеження");
  }
  return String(cat)
    .replace("Блокировка ", "Blocked: ")
    .replace("Ошибка ", "Error: ")
    .replace("Ограничение ", "Limit: ");
}

const BACKEND_EXACT_I18N = new Map([
  ["После изменения заново откройте тред в Codex; перестроение проекции может занять время.", {
    en: "Reopen the thread in Codex after this change; rebuilding the projection may take a moment.",
    uk: "Після зміни заново відкрийте тред у Codex; перебудова проєкції може зайняти час.",
  }],
  ["После изменения заново откройте тред в Codex.", {
    en: "Reopen the thread in Codex after this change.",
    uk: "Після зміни заново відкрийте тред у Codex.",
  }],
  ["ТЕСТ-РЕЖИМ: изменения пишутся в песочницу.", {
    en: "TEST MODE: changes are written to the sandbox.",
    uk: "ТЕСТ-РЕЖИМ: зміни записуються в пісочницю.",
  }],
  ["ТЕСТ-РЕЖИМ: изменения сохраняются в песочницу.", {
    en: "TEST MODE: changes are saved to the sandbox.",
    uk: "ТЕСТ-РЕЖИМ: зміни зберігаються в пісочницю.",
  }],
  ["ТЕСТ-РЕЖИМ: изменения сохранены в песочницу.", {
    en: "TEST MODE: changes were saved to the sandbox.",
    uk: "ТЕСТ-РЕЖИМ: зміни збережені в пісочницю.",
  }],
  ["Тест-режим: данные пишутся в песочницу.", {
    en: "Test mode: data is written to the sandbox.",
    uk: "Тест-режим: дані записуються в пісочницю.",
  }],
  ["Тест-режим: изменения пишутся в песочницу.", {
    en: "Test mode: changes are written to the sandbox.",
    uk: "Тест-режим: зміни записуються в пісочницю.",
  }],
  ["Обнаружен запущенный Codex. Перезапустите приложение для обновления списка.", {
    en: "Codex is running. Restart Codex to refresh the thread list.",
    uk: "Виявлено запущений Codex. Перезапустіть застосунок для оновлення списку.",
  }],
  ["Чат успешно разблокирован K1tty Tools. Обновите диалог в приложении Codex.", {
    en: "Dialogue unlocked by K1tty Tools. Reopen the thread in Codex.",
    uk: "Чат успішно розблоковано K1tty Tools. Оновіть діалог у застосунку Codex.",
  }],
  ["Чат заблокирован. Вы можете разбанить его в любой момент.", {
    en: "Dialogue locked. You can unlock it anytime.",
    uk: "Чат заблоковано. Ви можете розблокувати його в будь-який момент.",
  }],
  ["Файл диалога занят Codex. Закройте этот тред в Codex или закройте приложение.", {
    en: "Thread file is in use by Codex. Close this thread or quit Codex.",
    uk: "Файл діалогу зайнятий Codex. Закрийте цей тред у Codex або закрийте застосунок.",
  }],
  ["База проекций Codex занята. Закройте Codex и повторите.", {
    en: "Codex projection database is busy. Close Codex and try again.",
    uk: "База проєкцій Codex зайнята. Закрийте Codex і повторіть.",
  }],
  ["Файл занят Codex. Закройте активный тред.", {
    en: "File is in use by Codex. Close the active thread.",
    uk: "Файл зайнятий Codex. Закрийте активний тред.",
  }],
  ["История изменилась после предпросмотра.", {
    en: "Conversation changed after preview. Reopen the message and try again.",
    uk: "Історія змінилася після перегляду. Відкрийте повідомлення знову.",
  }],
  ["Изменение многосегментного треда вне песочницы недоступно (только чтение).", {
    en: "Editing multi-file threads outside sandbox is unavailable (read-only).",
    uk: "Зміна багатосегментного треду поза пісочницею недоступна (лише читання).",
  }],
  ["Очистка многосегментного треда вне песочницы недоступна.", {
    en: "Cleaning multi-file threads outside sandbox is unavailable.",
    uk: "Очищення багатосегментного треду поза пісочницею недоступне.",
  }],
  ["Обрезка начала многосегментного треда пока не поддерживается", {
    en: "Trimming the start of a multi-file thread is not supported yet.",
    uk: "Обрізання початку багатосегментного треду поки не підтримується.",
  }],
  ["Удаление всего файла треда не поддерживается", {
    en: "Deleting the entire thread file via cut is not supported.",
    uk: "Видалення всього файлу треду не підтримується.",
  }],
  ["Нельзя удалить метаданные сессии", {
    en: "Cannot remove session metadata.",
    uk: "Не можна видалити метадані сесії.",
  }],
  ["Копия без backup.meta.json", {
    en: "Backup is missing backup.meta.json",
    uk: "Копія без backup.meta.json",
  }],
  ["Старая копия без контрольных сумм требует ручного восстановления", {
    en: "Legacy backup without checksums requires manual restore.",
    uk: "Стара копія без контрольних сум потребує ручного відновлення.",
  }],
  ["Старая копия без контрольных сумм требует ручного восстановления.", {
    en: "Legacy backup without checksums requires manual restore.",
    uk: "Стара копія без контрольних сум потребує ручного відновлення.",
  }],
  ["Укажите причину блокировки чата.", {
    en: "Enter a lock reason message.",
    uk: "Вкажіть причину блокування чату.",
  }],
  ["Укажите причину блокировки.", {
    en: "Enter a lock reason.",
    uk: "Вкажіть причину блокування.",
  }],
  ["Обнаружен запущенный процесс Claude Code. Перезапустите сессию в терминале.", {
    en: "Claude Code process is running. Restart the session in your terminal.",
    uk: "Виявлено запущений процес Claude Code. Перезапустіть сесію в терміналі.",
  }],
  ["Запущен Claude. Перезапустите сессию в приложении или терминале.", {
    en: "Claude is running. Restart the session in the app or terminal.",
    uk: "Запущено Claude. Перезапустіть сесію в застосунку або терміналі.",
  }],
  ["Запущен Claude. Переоткройте сессию для обновления.", {
    en: "Claude is running. Reopen the session to see updated messages.",
    uk: "Запущено Claude. Перевідкрийте сесію для оновлення.",
  }],
  ["Файл сессии занят Claude. Закройте активную сессию Claude и повторите.", {
    en: "Session file is locked by Claude. Close the active Claude session and retry.",
    uk: "Файл сесії зайнятий Claude. Закрийте активну сесію Claude і повторіть.",
  }],
  ["Файл сессии доступен только для чтения.", {
    en: "Session file is read-only.",
    uk: "Файл сесії доступний лише для читання.",
  }],
  ["Сессия изменилась после предпросмотра. Обновите страницу и повторите действие.", {
    en: "Session changed after preview. Refresh and try again.",
    uk: "Сесія змінилася після перегляду. Оновіть і повторіть дію.",
  }],
  ["Ключ не указывает на редактируемое сообщение Claude.", {
    en: "This entry is not an editable Claude message.",
    uk: "Ключ не вказує на повідомлення Claude, яке можна редагувати.",
  }],
  ["Введите текст уведомления.", {
    en: "Enter notice text.",
    uk: "Введіть текст сповіщення.",
  }],
  ["Укажите текст системного уведомления.", {
    en: "Enter system notice text.",
    uk: "Вкажіть текст системного сповіщення.",
  }],
  ["В цепочке уведомлений Claude обнаружена циклическая ссылка. Изменение отменено.", {
    en: "Circular parentUuid reference detected in Claude notices. Edit cancelled.",
    uk: "У ланцюжку сповіщень Claude виявлено циклічне посилання. Зміну скасовано.",
  }],
  ["OpenCode запущен, но база доступна в WAL-режиме. Переоткройте диалог в OpenCode после правки.", {
    en: "OpenCode is running, database is writable in WAL mode. Reopen the thread in OpenCode after editing.",
    uk: "OpenCode запущено, але база доступна в WAL-режимі. Перевідкрийте діалог в OpenCode після правки.",
  }],
  ["Диалог изменился во время редактирования. Откройте сообщение заново.", {
    en: "Dialogue changed while editing. Reopen the message and retry.",
    uk: "Діалог змінився під час редагування. Відкрийте повідомлення заново.",
  }],
  ["В тексте должен остаться блок <USER_REQUEST>…</USER_REQUEST>", {
    en: "Text must keep the <USER_REQUEST>...</USER_REQUEST> block.",
    uk: "У тексті має залишитися блок <USER_REQUEST>...</USER_REQUEST>.",
  }],
  ["Некорректный JSON для tool_calls", {
    en: "Invalid JSON for tool_calls.",
    uk: "Некоректний JSON для tool_calls.",
  }],
  ["Ожидался JSON-объект с полем tool_calls или массив вызовов", {
    en: "Expected a JSON object with tool_calls or an array of calls.",
    uk: "Очікувався JSON-об'єкт з полем tool_calls або масив викликів.",
  }],
  ["В этом служебном шаге нет редактируемого текстового поля в БД (возможно, бинарные данные или вложение).", {
    en: "This service step has no editable text field in the DB (likely binary data or attachment).",
    uk: "У цьому службовому кроці немає текстового поля для редагування в БД.",
  }],
  ["В этом сообщении не найден текст запроса для замены (возможно, только вложение)", {
    en: "No request text found to replace in this message (possibly attachment only).",
    uk: "У цьому повідомленні не знайдено тексту запиту для заміни.",
  }],
  ["Пустой текст, сохранение отменено.", {
    en: "Text is empty, save cancelled.",
    uk: "Порожній текст, збереження скасовано.",
  }],
  ["Пустой текст, сохранение не выполнено.", {
    en: "Text is empty, save cancelled.",
    uk: "Порожній текст, збереження не виконано.",
  }],
  ["Выберите хотя бы одну опцию очистки.", {
    en: "Select at least one cleanup option.",
    uk: "Оберіть принаймні одну опцію очищення.",
  }],
  ["Внутренняя ошибка операции. Проверьте резервную копию.", {
    en: "Internal operation error. Please check your backup.",
    uk: "Внутрішня помилка операції. Перевірте резервну копію.",
  }],
  ["Удаление одиночной записи не поддерживается этим провайдером", {
    en: "Deleting individual entries is not supported by this provider.",
    uk: "Видалення окремого запису не підтримується цим провайдером.",
  }],
  ["Требуется подтверждение.", {
    en: "Confirmation required.",
    uk: "Потрібне підтвердження.",
  }],
  ["Файл занят другим процессом.", {
    en: "File is in use by another process.",
    uk: "Файл зайнятий іншим процесом.",
  }],
  ["Экспорт устарел. Экспортируйте диалог ещё раз.", {
    en: "Export expired. Please export the dialogue again.",
    uk: "Експорт застарів. Експортуйте діалог ще раз.",
  }],
  ["Файл импорта устарел. Выберите его ещё раз.", {
    en: "Import token expired. Please select the file again.",
    uk: "Файл імпорту застарів. Оберіть його ще раз.",
  }],
  ["Пустой файл.", {
    en: "File is empty.",
    uk: "Порожній файл.",
  }],
  ["Архив превышает допустимый размер 512 МиБ.", {
    en: "Archive exceeds the 512 MiB limit.",
    uk: "Архів перевищує допустимий розмір 512 МіБ.",
  }],
  ["В выбранном диалоге нет сообщений для конвертации.", {
    en: "No messages to convert in this dialogue.",
    uk: "У вибраному діалозі немає повідомлень для конвертації.",
  }],
  ["В выбранном диалоге нет сообщений для экспорта.", {
    en: "No messages to export in this dialogue.",
    uk: "У вибраному діалозі немає повідомлень для експорту.",
  }],
  ["В файле нет сообщений для импорта.", {
    en: "No messages found to import in this archive.",
    uk: "У файлі немає повідомлень для імпорту.",
  }],
  ["Системные уведомления доступны только для диалогов Claude.", {
    en: "System notices are only available for Claude dialogues.",
    uk: "Системні сповіщення доступні лише для діалогів Claude.",
  }],
  ["Живой анлок БД поддерживается только для Antigravity.", {
    en: "Live DB unlock is only supported for Antigravity.",
    uk: "Живий анлок БД підтримується лише для Antigravity.",
  }],
  ["Опишите тему или сценарий будущего диалога.", {
    en: "Describe the topic or scenario for the dialogue.",
    uk: "Опишіть тему або сценарій майбутнього діалогу.",
  }],
  ["Модель вернула ответ не в JSON-формате. Попробуйте повторить генерацию.", {
    en: "Model did not return valid JSON. Please try generating again.",
    uk: "Модель повернула відповідь не у форматі JSON. Спробуйте повторити генерацію.",
  }],
  ["Модель вернула пустой список сообщений. Попробуйте уточнить описание сценария.", {
    en: "Model returned an empty message list. Try refining the scenario.",
    uk: "Модель повернула порожній список повідомлень. Спробуйте уточнити сценарій.",
  }],
]);

const BACKEND_PATTERNS = [
  [/^Авто-рестарт Hub:\s*перезапущен language_server \(PID:\s*(.+?)\)\.\s*(.+?) перечитает обновлённую БД\.?$/, (m, lang) =>
    lang === "uk"
      ? `Авто-рестарт Hub: перезапущено language_server (PID: ${m[1]}). ${m[2]} перечитає оновлену БД.`
      : `Hub auto-restarted: language_server (PID: ${m[1]}). ${m[2]} will reload the updated DB.`],
  [/^Live Unlock:\s*правка записана в WAL-БД (.+?) при активном диалоге\.\s*Чтобы приложение подхватило изменения из БД, переоткройте диалог или перезапустите Hub\.?$/, (m, lang) =>
    lang === "uk"
      ? `Live Unlock: правку записано в WAL-БД ${m[1]} при активному діалозі. Щоб застосунок підхопив зміни, перевідкрийте діалог або перезапустіть Hub.`
      : `Live Unlock: change written to WAL DB ${m[1]} while active. Reopen the dialogue or restart Hub for the app to pick it up.`],
  [/^(.+?) запущен, но файлы этого диалога свободны\.\s*Изменения появятся в приложении после его перезапуска\.?$/, (m, lang) =>
    lang === "uk"
      ? `${m[1]} запущено, але файли цього діалогу вільні. Зміни з'являться після перезапуску застосунку.`
      : `${m[1]} is running, but this dialogue's files are unlocked. Changes will appear after restarting ${m[1]}.`],
  [/^Запущено:\s*(.+?),\s*файлы свободны\.\s*Изменения применятся после перезапуска\.?$/, (m, lang) =>
    lang === "uk"
      ? `Запущено: ${m[1]}, файли вільні. Зміни застосуються після перезапуску.`
      : `Running: ${m[1]}, files are unlocked. Changes take effect after restart.`],
  [/^Запущено:\s*(.+?)\.\s*Закройте тред в Codex перед правкой и откройте заново после\.?$/, (m, lang) =>
    lang === "uk"
      ? `Запущено: ${m[1]}. Закрийте тред у Codex перед правкою і відкрийте знову після.`
      : `Running: ${m[1]}. Close the thread in Codex before editing and reopen it afterward.`],
  [/^Запущено:\s*(.+?)\.\s*Закройте активную сессию перед правкой\.?$/, (m, lang) =>
    lang === "uk"
      ? `Запущено: ${m[1]}. Закрийте активну сесію перед правкою.`
      : `Running: ${m[1]}. Close the active session before editing.`],
  [/^Запущено:\s*(.+?)\.\s*Переоткройте диалог в OpenCode после правки\.?$/, (m, lang) =>
    lang === "uk"
      ? `Запущено: ${m[1]}. Перевідкрийте діалог в OpenCode після правки.`
      : `Running: ${m[1]}. Reopen the thread in OpenCode after editing.`],
  [/^Файлы диалога (.+?) удерживаются процессом language_server\.exe\.\s*Перезапустите Hub или включите «Авто-рестарт Antigravity Hub»\.?$/, (m, lang) =>
    lang === "uk"
      ? `Файли діалогу ${m[1]} утримуються процесом language_server.exe. Перезапустіть Hub або увімкніть авто-рестарт Hub.`
      : `Dialogue files (${m[1]}) are held by language_server.exe. Restart Hub or enable Auto-restart Hub.`],
  [/^Файлы диалогов заняты \((.+?)\)\.\s*Закройте приложение для правки\.?$/, (m, lang) =>
    lang === "uk"
      ? `Файли діалогів зайняті (${m[1]}). Закрийте застосунок для редагування.`
      : `Dialogue files are busy (${m[1]}). Close the app to edit.`],
  [/^SQLite-база (.+?) сейчас физически занята\.\s*Подождите секунду или перезапустите Hub\.?$/, (m, lang) =>
    lang === "uk"
      ? `SQLite-база ${m[1]} зараз фізично зайнята. Зачекайте секунду або перезапустіть Hub.`
      : `SQLite database ${m[1]} is currently busy. Wait a moment or restart Hub.`],
  [/^База сводок (.+?) сейчас физически занята\.\s*Подождите секунду или перезапустите Hub\.?$/, (m, lang) =>
    lang === "uk"
      ? `База зведень ${m[1]} зараз фізично зайнята. Зачекайте секунду або перезапустіть Hub.`
      : `Summaries database ${m[1]} is currently busy. Wait a moment or restart Hub.`],
  [/^Файл диалога (.+?) занят(?:\s*\((.+?)\))?\.\s*Закройте (.+?) и повторите\.?$/, (m, lang) =>
    lang === "uk"
      ? `Файл діалогу ${m[1]} зайнятий${m[2] ? ` (${m[2]})` : ""}. Закрийте ${m[3]} і повторіть.`
      : `Dialogue file ${m[1]} is locked${m[2] ? ` (${m[2]})` : ""}. Close ${m[3]} and retry.`],
  [/^База данных OpenCode занята \((.+?)\)\.\s*Закройте OpenCode и повторите\.?$/, (m, lang) =>
    lang === "uk"
      ? `База даних OpenCode зайнята (${m[1]}). Закрийте OpenCode і повторіть.`
      : `OpenCode database is locked (${m[1]}). Close OpenCode and retry.`],
  [/^База занята \((.+?)\)\.\s*Закройте OpenCode для правки\.?$/, (m, lang) =>
    lang === "uk"
      ? `База зайнята (${m[1]}). Закрийте OpenCode для правки.`
      : `Database is busy (${m[1]}). Close OpenCode to edit.`],
  [/^База (.+?) занята(?:\s*\((.+?)\))?\.\s*Закройте (.+?) и повторіть\.?$/, (m, lang) =>
    lang === "uk"
      ? `База ${m[1]} зайнята${m[2] ? ` (${m[2]})` : ""}. Закрийте ${m[3]} і повторіть.`
      : `Database ${m[1]} is locked${m[2] ? ` (${m[2]})` : ""}. Close ${m[3]} and retry.`],
  [/^Тред (?:Codex )?(.+?) не найден\.?$/, (m, lang) =>
    lang === "uk" ? `Тред ${m[1]} не знайдено.` : `Thread ${m[1]} not found.`],
  [/^Диалог (.+?) не найден\.?$/, (m, lang) =>
    lang === "uk" ? `Діалог ${m[1]} не знайдено.` : `Dialogue ${m[1]} not found.`],
  [/^Сессия OpenCode (.+?) не найдена\.?$/, (m, lang) =>
    lang === "uk" ? `Сесію OpenCode ${m[1]} не знайдено.` : `OpenCode session ${m[1]} not found.`],
  [/^Файл сессии (.+?) не найден\.?$/, (m, lang) =>
    lang === "uk" ? `Файл сесії ${m[1]} не знайдено.` : `Session file ${m[1]} not found.`],
  [/^Запись с ключом (.+?) не найдена в сессии\.?$/, (m, lang) =>
    lang === "uk" ? `Запис із ключем ${m[1]} не знайдено в сесії.` : `Entry ${m[1]} not found in session.`],
  [/^Шага #(.+?) нет в базе данных \(существует только в транскрипте\), править нечего\.?$/, (m, lang) =>
    lang === "uk"
      ? `Кроку #${m[1]} немає в базі даних (існує лише в транскрипті), редагувати нічого.`
      : `Step #${m[1]} is not in the DB (transcript-only), nothing to edit.`],
  [/^Шаг типа (.+?) не поддерживает редактирование текста\.?$/, (m, lang) =>
    lang === "uk" ? `Крок типу ${m[1]} не підтримує редагування тексту.` : `Step type ${m[1]} does not support text editing.`],
  [/^Тип сообщения (.+?) не поддерживает редактирование\.?$/, (m, lang) =>
    lang === "uk" ? `Тип повідомлення ${m[1]} не підтримує редагування.` : `Message type ${m[1]} is not editable.`],
  [/^Фрагмент типа (.+?) не поддерживает редактирование\.?$/, (m, lang) =>
    lang === "uk" ? `Фрагмент типу ${m[1]} не підтримує редагування.` : `Part type ${m[1]} is not editable.`],
  [/^Файл занят или недоступен:\s*(.+)$/, (m, lang) =>
    lang === "uk" ? `Файл зайнятий або недоступний: ${m[1]}` : `File is locked or unavailable: ${m[1]}`],
  [/^Укажите API-ключ (.+?) перед генерацией\.?$/, (m, lang) =>
    lang === "uk" ? `Вкажіть API-ключ ${m[1]} перед генерацією.` : `Enter an API key for ${m[1]} before generating.`],
  [/^Укажите API-ключ (.+?) для загрузки списка моделей\.?$/, (m, lang) =>
    lang === "uk" ? `Вкажіть API-ключ ${m[1]} для завантаження списку моделей.` : `Enter an API key for ${m[1]} to fetch models.`],
  [/^Неверный API-ключ (.+?) \(401\)\..*$/, (m, lang) =>
    lang === "uk" ? `Невірний API-ключ ${m[1]} (401). Перевірте ключ і повторіть.` : `Invalid ${m[1]} API key (401). Check your key and retry.`],
  [/^Недостаточно средств на балансе (.+?) \(402\)\..*$/, (m, lang) =>
    lang === "uk" ? `Недостатньо коштів на балансі ${m[1]} (402). Оберіть безкоштовну модель (:free) або поповніть баланс.` : `Insufficient ${m[1]} balance (402). Pick a :free model or top up.`],
  [/^Превышен лимит запросов (.+?) \(429\)\..*$/, (m, lang) =>
    lang === "uk" ? `Перевищено ліміт запитів ${m[1]} (429). Спробуйте трохи пізніше або перемкніть модель.` : `${m[1]} rate limit exceeded (429). Wait a moment or switch models.`],
  [/^Ошибка (.+?) API \(HTTP (\d+)\)(?::\s*(.*))?\.?$/, (m, lang) =>
    lang === "uk"
      ? `Помилка ${m[1]} API (HTTP ${m[2]})${m[3] ? `: ${m[3]}` : "."}`
      : `${m[1]} API error (HTTP ${m[2]})${m[3] ? `: ${m[3]}` : "."}`],
  [/^Сбой соединения с (.+?):\s*(.+)$/, (m, lang) =>
    lang === "uk" ? `Збій з'єднання з ${m[1]}: ${m[2]}` : `Connection error with ${m[1]}: ${m[2]}`],
  [/^Не удалось подключиться к (.+?):\s*(.+)$/, (m, lang) =>
    lang === "uk" ? `Не вдалося підключитися до ${m[1]}: ${m[2]}` : `Could not connect to ${m[1]}: ${m[2]}`],
  [/^Модель вернула ответ не в JSON-формате\.\s*Ответ модели:\s*(.+)$/, (m, lang) =>
    lang === "uk" ? `Модель повернула відповідь не у форматі JSON. Відповідь: ${m[1]}` : `Model did not return JSON. Response: ${m[1]}`],
  [/^(.+?) исчерпал лимит токенов на размышления \(finish_reason=length\)\..*$/, (m, lang) =>
    lang === "uk" ? `${m[1]} вичерпав ліміт токенів на роздуми (finish_reason=length). Зменште Effort до Off або Low.` : `${m[1]} exhausted reasoning token budget (finish_reason=length). Lower Effort to Off or Low.`],
  [/^Ответ (.+?) оборвался по лимиту токенов \(finish_reason=length\)\..*$/, (m, lang) =>
    lang === "uk" ? `Відповідь ${m[1]} обірвалася через ліміт токенів (finish_reason=length). Зменште Effort або оберіть коротший діалог.` : `${m[1]} response truncated at token limit (finish_reason=length). Lower Effort or choose a shorter dialogue.`],
  [/^(.+?) заблокировал ответ фильтром контента \(finish_reason=content_filter\)\..*$/, (m, lang) =>
    lang === "uk" ? `${m[1]} заблокував відповідь фільтром контенту (finish_reason=content_filter). Спробуйте іншу модель або формулювання.` : `${m[1]} blocked output with content filter (finish_reason=content_filter). Try another model or prompt.`],
  [/^(.+?) вернул пустой ответ \(finish_reason=([^)]+)\)\..*$/, (m, lang) =>
    lang === "uk" ? `${m[1]} повернув порожню відповідь (finish_reason=${m[2]}). Зменште Effort або оберіть іншу модель.` : `${m[1]} returned empty output (finish_reason=${m[2]}). Lower Effort or switch models.`],
  [/^(.+?) вернул пустой ответ\..*$/, (m, lang) =>
    lang === "uk" ? `${m[1]} повернув порожню відповідь. Спробуйте інший Effort або модель.` : `${m[1]} returned empty output. Try another Effort or model.`],
];

function localizeBackendText(raw) {
  if (raw == null) return "";
  const text = String(raw);
  if (!text || CUR_LANG === "ru") return text;
  const lang = CUR_LANG === "uk" ? "uk" : "en";
  if (text.includes("\n")) {
    return text.split("\n").map((part) => localizeBackendText(part)).join("\n");
  }
  const clean = text.trim().replace(/\s+/g, " ");
  const exact = BACKEND_EXACT_I18N.get(clean);
  if (exact) return exact[lang] || text;
  for (const [re, fn] of BACKEND_PATTERNS) {
    const match = clean.match(re);
    if (match) return fn(match, lang);
  }
  return text;
}

const PROV = {
  antigravity:     { name: "Antigravity",     icon: "/static/icons/antigravity.svg",     idx: 1 },
  antigravity_cli: { name: "Antigravity CLI", icon: "/static/icons/antigravity-cli.svg", idx: 2 },
  codex:           { name: "Codex",           icon: "/static/icons/codex.svg",           idx: 3 },
  claude:          { name: "Claude",          icon: "/static/icons/claude.svg",          idx: 4 },
  opencode:        { name: "OpenCode",        icon: "/static/icons/opencode.svg",        idx: 5 },
};
const PROV_ORDER = ["antigravity", "antigravity_cli", "codex", "claude", "opencode"];

function aiImg(provId, cls = "") {
  const p = PROV[provId];
  if (!p) return "";
  return `<img${cls ? ` class="${cls}"` : ""} src="${p.icon}" alt="${esc(p.name)}">`;
}

function applyPrivacyUI() {
  document.body.classList.toggle("privacy-mode", PRIVACY_ON);
  const btn = $("#privacyBtn");
  if (btn) {
    btn.classList.toggle("privacy-active", PRIVACY_ON);
    btn.setAttribute("aria-pressed", PRIVACY_ON ? "true" : "false");
    const tip = PRIVACY_ON ? t("privacy_on_tip") : t("privacy_tip");
    btn.title = tip;
    btn.setAttribute("aria-label", tip);
    btn.innerHTML = ico(PRIVACY_ON ? "eye-off" : "eye");
  }
  const titleEl = $("#threadTitle");
  if (titleEl && STATE.active) {
    titleEl.title = PRIVACY_ON ? "" : STATE.active.title;
  }
}

function setPrivacy(next) {
  PRIVACY_ON = !!next;
  try { localStorage.setItem(PRIVACY_KEY, PRIVACY_ON ? "1" : "0"); } catch {}
  applyPrivacyUI();
}

let autoBackupPending = false;
function applyAutoBackupUI() {
  const on = STATE.settings?.auto_backup !== false;
  for (const [inpId, wrapId] of [
    ["#ovAutoBackupToggle", "#ovAutoBackupWrap"],
    ["#bkAutoBackupToggle", "#bkAutoBackupWrap"],
  ]) {
    const inp = $(inpId);
    const wrap = $(wrapId);
    if (inp) {
      inp.checked = on;
      inp.disabled = autoBackupPending;
    }
    if (wrap) {
      wrap.classList.toggle("is-on", on);
      wrap.setAttribute("aria-busy", String(autoBackupPending));
    }
  }
}

async function setAutoBackup(next) {
  if (autoBackupPending) { applyAutoBackupUI(); return; }
  const val = !!next;
  const previous = STATE.settings?.auto_backup !== false;
  if (val === previous) { applyAutoBackupUI(); return; }
  autoBackupPending = true;
  STATE.settings = { ...(STATE.settings || {}), auto_backup: val };
  applyAutoBackupUI();
  try {
    const r = await rpc("set_settings", "all", { auto_backup: val });
    if (r.settings) STATE.settings = r.settings;
    toast(t(val ? "toast_autobk_on" : "toast_autobk_off"), "ok");
  } catch (e) {
    STATE.settings = { ...(STATE.settings || {}), auto_backup: previous };
    toast(e.message, "err");
  } finally {
    autoBackupPending = false;
    applyAutoBackupUI();
  }
}

let autoRestartHubPending = false;
function applyAutoRestartHubUI() {
  const on = STATE.settings?.auto_restart_hub === true;
  const inp = $("#ovAutoRestartHubToggle");
  const wrap = $("#ovAutoRestartHubWrap");
  if (inp) {
    inp.checked = on;
    inp.disabled = autoRestartHubPending;
  }
  if (wrap) {
    wrap.classList.toggle("is-on", on);
    wrap.setAttribute("aria-busy", String(autoRestartHubPending));
  }
}

async function setAutoRestartHub(next) {
  if (autoRestartHubPending) { applyAutoRestartHubUI(); return; }
  const val = !!next;
  const previous = STATE.settings?.auto_restart_hub === true;
  if (val === previous) { applyAutoRestartHubUI(); return; }
  autoRestartHubPending = true;
  STATE.settings = { ...(STATE.settings || {}), auto_restart_hub: val };
  applyAutoRestartHubUI();
  refreshStatusBadge();
  try {
    const r = await rpc("set_settings", "all", { auto_restart_hub: val });
    if (r.settings) STATE.settings = r.settings;
    toast(t(val ? "toast_autohub_on" : "toast_autohub_off"), "ok");
  } catch (e) {
    STATE.settings = { ...(STATE.settings || {}), auto_restart_hub: previous };
    toast(e.message, "err");
  } finally {
    autoRestartHubPending = false;
    applyAutoRestartHubUI();
    refreshStatusBadge();
  }
}

function applyWinterUI() {
  const on = window.K1ttyWinter ? window.K1ttyWinter.isEnabled() : document.body.classList.contains("winter-theme");
  const btn = $("#winterBtn");
  if (btn) {
    btn.classList.toggle("winter-active", on);
    btn.setAttribute("aria-pressed", on ? "true" : "false");
    const tip = on ? t("winter_on_tip") : t("winter_tip");
    btn.title = tip;
    btn.setAttribute("aria-label", tip);
  }
}

function applyI18n(opts) {
  document.documentElement.lang = CUR_LANG;
  $$("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  $$("[data-i18n-placeholder]").forEach((el) => {
    el.placeholder = t(el.dataset.i18nPlaceholder);
  });
  $$("[data-i18n-title]").forEach((el) => {
    el.title = t(el.dataset.i18nTitle);
  });
  $$("[data-i18n-aria]").forEach((el) => {
    el.setAttribute("aria-label", t(el.dataset.i18nAria));
  });
  const sign = $("#welcomeSign");
  if (sign) {
    sign.innerHTML = `${esc(t("welcome_sign_prefix"))} <span>${esc(t("welcome_sign_names"))}</span>`;
  }
  window.K1ttyDesktop?.setWindowLabels?.({
    minimize: t("window_minimize"),
    maximize: t("window_maximize"),
    restore: t("window_restore"),
    close: t("window_close"),
  });
  applyPrivacyUI();
  applyWinterUI();
  applyAutoBackupUI();
  applyAutoRestartHubUI();
  if (!STATE.active) {
    $("#threadTitle").textContent = t("overview");
    $("#threadTitle").classList.remove("is-thread");
  } else {
    if (!STATE.active.readonlyBackup) {
      updateThreadLockBtn();
      const activeConv = findConvByKey(STATE.active.provider, STATE.active.id);
      renderSubagentBanner(activeConv || null);
    }
    if (STATE.active.blockedInfo && STATE.active.blockedInfo.is_blocked && !$("#unlockerCard")?.classList.contains("hidden")) {
      showUnlockerCard(STATE.active.blockedInfo, false);
    }
    if (STATE.active.lastTurns && !STATE.active.loading && !STATE.active.paging) {
       
       
      STATE.active.languageRender = commitThreadTranscript(STATE.loadingThreadToken, STATE.active.lastTurns, !!STATE.active.hasMore, { preserve: true })
        .catch((error) => toast(error.message, "err"));
    }
  }
  if (noticeCtx) renderNoticeState();
  if ($("#tasksModal")?.classList.contains("open")) renderTasksList();
  syncWelcomeControls();
  if (!opts?.skipSidebar) renderSidebar();
  if (!STATE.active) renderOverview();
  refreshStatusBadge();
}

function setLang(lang) {
  if (!I18N[lang] || CUR_LANG === lang) return Promise.resolve();
  CUR_LANG = lang;
  try { localStorage.setItem(LANG_KEY, lang); } catch {}
  applyI18n();
  return STATE.active?.languageRender || Promise.resolve();
}

let loadCount = 0;
function startLoad() {
  loadCount++;
  $("#topLoader")?.classList.add("active");
}
function stopLoad() {
  loadCount = Math.max(0, loadCount - 1);
  if (loadCount === 0) $("#topLoader")?.classList.remove("active");
}

let WS_READY = false;
let WAS_CONNECTED = false;
const jobHandlers = new Map();
const finishedJobs = new Map();

function onNativeMessage(m) {
  if (m.type === "job") return onJobEvent(m.job);
  if (m.type === "procs") return onProcsUpdate(m.providers);
  if (m.type === "conv_lock") return onConvLockUpdate(m);
  if (m.type === "changed") {
    if (typeof invalidateThreadCache === "function") invalidateThreadCache(m.provider || null, m.cid || null);
    if (typeof scheduleBackgroundRefresh === "function") scheduleBackgroundRefresh(600);
    return;
  }
  if (m.type === "settings" && m.settings) {
    STATE.settings = m.settings;
    applyAutoBackupUI();
    applyAutoRestartHubUI();
    refreshStatusBadge();
    return;
  }
  if (m.type === "hello") {
    const bid = String(m.boot_id || "");
    try {
      if (bid) sessionStorage.setItem("k1tty_boot_id", bid);
      if (localStorage.getItem("k1tty_welcome_v2_seen") !== "1") {
        requestAnimationFrame(() => openWelcome());
      }
    } catch {
      requestAnimationFrame(() => openWelcome());
    }
  }
}

async function wsConnect() {
  try {
    if (!window.K1ttyDesktop) throw new Error("Start K1tty Tools with the desktop application.");
    await window.K1ttyDesktop.connect(onNativeMessage);
    WS_READY = true;
    WAS_CONNECTED = true;
    if (!window.__booted) {
      window.__booted = true;
      boot();
    } else {
      refreshAll(false);
    }
  } catch (error) {
    WS_READY = false;
    toast(error.message, "err");
  }
}

function rpc(op, provider = "all", data = {}) {
  if (!WS_READY) return Promise.reject(new Error(t("err_no_conn")));
  return window.K1ttyDesktop.rpc(op, provider, data);
}

window.addEventListener("k1tty-error", (event) => toast(event.detail, "err"));

const PHASE_PCT = { start: 12, read: 34, backup: 34, cut: 68, edit: 68, write: 72, lock: 72, unlock: 72, restore: 68, leak: 90, done: 100 };
let jobHideTimer = 0;
let lastJobUiKey = "";

function onJobEvent(job) {
  const bar = $("#jobBar");
  const isFinal = job.state === "done" || job.state === "error";
  const pct = PHASE_PCT[job.phase] ?? 20;
  const uiKey = `${job.state}|${job.phase}|${pct}|${CUR_LANG}`;
  if (jobHideTimer) {
    clearTimeout(jobHideTimer);
    jobHideTimer = 0;
  }
  if (bar && (bar.classList.contains("hidden") || uiKey !== lastJobUiKey)) {
    lastJobUiKey = uiKey;
    bar.classList.remove("hidden");
    bar.classList.toggle("is-error", job.state === "error");
    const pkey = "phase_" + job.phase;
    const phaseEl = $("#jobPhase");
    const pctEl = $("#jobPct");
    const fillEl = $("#jobFill");
    if (phaseEl) phaseEl.textContent = (I18N[CUR_LANG] && I18N[CUR_LANG][pkey]) ? t(pkey) : job.phase;
    if (pctEl) pctEl.textContent = pct + "%";
    if (fillEl) fillEl.style.transform = `scaleX(${pct / 100})`;
  }

  if (isFinal) {
    finishedJobs.set(job.id, job);
    jobHideTimer = setTimeout(() => {
      jobHideTimer = 0;
      lastJobUiKey = "";
      bar?.classList.add("hidden");
      bar?.classList.remove("is-error");
      const fillEl = $("#jobFill");
      if (fillEl) fillEl.style.transform = "scaleX(0)";
    }, job.state === "done" ? 750 : 1400);
    const h = jobHandlers.get(job.id);
    if (h) {
      jobHandlers.delete(job.id);
      finishedJobs.delete(job.id);
      if (job.state === "done") h.resolve(job);
      else h.reject(new Error(localizeBackendText(job.error) || t("err_op")));
    }
  }
  while (finishedJobs.size > 60) finishedJobs.delete(finishedJobs.keys().next().value);
}

function waitJob(jobId) {
  const done = finishedJobs.get(jobId);
  if (done) {
    finishedJobs.delete(jobId);
    return done.state === "done" ? Promise.resolve(done) : Promise.reject(new Error(localizeBackendText(done.error) || t("err_op")));
  }
  return new Promise((resolve, reject) => jobHandlers.set(jobId, { resolve, reject }));
}

const ARMED = new WeakMap();
const ARMED_BTNS = new Set();

function disarmButton(btn) {
  const st = ARMED.get(btn);
  if (!st) return;
  clearTimeout(st.timer);
  ARMED.delete(btn);
  ARMED_BTNS.delete(btn);
  btn.classList.remove("armed");
  const lbl = btn.querySelector(".arm-label");
  if (lbl) lbl.textContent = st.origLabel;
  else btn.innerHTML = st.origHtml;
}

function disarmAll(exceptBtn = null) {
  if (ARMED_BTNS.size === 0) return;
  for (const b of Array.from(ARMED_BTNS)) {
    if (b !== exceptBtn) disarmButton(b);
  }
}

function handleArmedClick(btn, armedText, onConfirm) {
  if (ARMED.has(btn)) {
    disarmButton(btn);
    onConfirm();
    return;
  }
  disarmAll(btn);
  const lbl = btn.querySelector(".arm-label");
  const origLabel = lbl ? lbl.textContent : "";
  const origHtml = btn.innerHTML;
  if (lbl) {
    lbl.textContent = armedText;
  } else {
    btn.innerHTML = `${ico("warn")}<span>${esc(armedText)}</span><span class="arm-bar"></span>`;
  }
  btn.classList.remove("armed");
  void btn.offsetWidth;
  btn.classList.add("armed");

  const timer = setTimeout(() => disarmButton(btn), 4000);
  ARMED.set(btn, { timer, origLabel, origHtml });
  ARMED_BTNS.add(btn);
}

document.addEventListener("click", (ev) => {
  if (ARMED_BTNS.size === 0) return;
  if (!ev.target.closest(".armed")) disarmAll();
}, true);

let toastTimer = null;
function toast(msg, cls = "", action = null) {
  const localized = localizeBackendText(msg);
  const tEl = $("#toast");
  const iconName = cls === "ok" ? "check-circle" : cls === "err" ? "alert" : "info";
  tEl.className = "toast show " + cls;
  tEl.innerHTML = `${ico(iconName)}<span>${esc(localized)}</span>` +
    (action ? `<button class="btn sm" id="toastActBtn">${esc(action.label)}</button>` : "");
  if (action) {
    $("#toastActBtn").onclick = () => {
      tEl.classList.remove("show");
      clearTimeout(toastTimer);
      action.onClick();
    };
  }
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => tEl.classList.remove("show"), action ? 7500 : 3400);
}

function openModal(id) {
  closeCtxMenu();
  disarmAll();
  document.getElementById(id)?.classList.add("open");
}
function isModalPending(id) {
  if (id === "tasksModal") return !!tasksCtx?.pending;
  if (id === "noticeModal") return !!noticeCtx?.pending;
  if (id === "cutModal") return !!cutCtx?.pending;
  if (id === "editModal") return !!editCtx?.pending;
  if (id === "lockModal") return !!lockCtx?.pending;
  if (id === "slimModal") return !!slimCtx?.pending;
  if (id === "importModal") return !!importCtx?.pending;
  if (id === "generateModal") return !!genCtx?.busy;
  if (id === "convertModal") return !!convertCtx?.pending;
  if (id === "exportModal") return !!exportCtx?.pending;
  if (id === "bkModal") return !!bkModalCtx?.pending;
  if (id === "deleteAllBkModal") return deleteAllBkPending;
  return false;
}
function closeModal(id, opts = {}) {
  if (!opts.force && isModalPending(id)) return false;
  if (id === "tasksModal" && tasksCtx) tasksCtx.escArmed = false;
  disarmAll();
  document.getElementById(id)?.classList.remove("open");
  if (id === "welcomeModal") {
    stopWelcomeCycle();
    try { localStorage.setItem("k1tty_welcome_v2_seen", "1"); } catch {}
  }
  return true;
}

function fmtSize(bytes) {
  if (bytes == null || isNaN(bytes)) return "0 " + t("u_b");
  if (bytes < 1024) return Math.round(bytes) + " " + t("u_b");
  if (bytes < 1048576) return Math.round(bytes / 1024) + " " + t("u_kb");
  if (bytes < 1073741824) return (bytes / 1048576).toFixed(1) + " " + t("u_mb");
  return (bytes / 1073741824).toFixed(1) + " " + t("u_gb");
}

const dateFormatters = new Map();
function fmtTime(s) {
  if (!s) return "";
  const d = new Date(s);
  if (isNaN(d)) return "";
  const locale = t("date_locale");
  if (!dateFormatters.has(locale)) dateFormatters.set(locale, new Intl.DateTimeFormat(locale, { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }));
  return dateFormatters.get(locale).format(d);
}

const CUR_YEAR = String(new Date().getFullYear());
function fmtShortMtime(s) {
  if (!s) return "";
  return String(s).replace("." + CUR_YEAR + " ", " ");
}

const escAttr = esc;

const RE_LOCAL_SPACE = /\s{2,}/;
const RE_LOCAL_FILE = /^file:\/\//i;
const RE_LOCAL_WIN = /^[A-Za-z]:[\\/]/;
const RE_LOCAL_UNC = /^\\\\[^\\/\s]+[\\/][^\\/\s]+/;
const RE_LOCAL_HOME = /^~[\\/]/;
const RE_LOCAL_ENV = /^%(?:USERPROFILE|APPDATA|LOCALAPPDATA|TEMP|TMP)%[\\/]/i;
const RE_LOCAL_UNIX = /^\/(?:Users|home|var|etc|opt|tmp|mnt|Volumes|Applications|Library|System|root|srv|usr|proc|dev)\//;

function isLocalPathTarget(raw) {
  const s = String(raw || "").trim();
  if (!s || s.length > 520 || RE_LOCAL_SPACE.test(s)) return false;
  if (RE_LOCAL_FILE.test(s)) return true;
  if (RE_LOCAL_WIN.test(s)) return true;
  if (RE_LOCAL_UNC.test(s)) return true;
  if (RE_LOCAL_HOME.test(s)) return true;
  if (RE_LOCAL_ENV.test(s)) return true;
  if (RE_LOCAL_UNIX.test(s)) return true;
  return false;
}

function decodePathDisplay(rawHref) {
  let raw = String(rawHref || "").trim();
  let lineLabel = "";
  const hashIdx = raw.indexOf("#");
  if (hashIdx >= 0) {
    const frag = raw.slice(hashIdx + 1).trim();
    raw = raw.slice(0, hashIdx);
    const lm = frag.match(/^L?(\d+(?:-L?\d+)?)$/i);
    if (lm) lineLabel = `L${lm[1].replace(/^L/i, "")}`;
  }
  const colonMatch = !lineLabel ? raw.match(/^(.*[^:]):(\d+(?:[-:]\d+)?)$/) : null;
  if (colonMatch && colonMatch[1].length > 2) {
    raw = colonMatch[1];
    lineLabel = `:${colonMatch[2]}`;
  }
  let decoded = raw;
  try { decoded = decodeURIComponent(raw); } catch {}
  if (/^file:\/\/\//i.test(decoded)) {
    decoded = decoded.slice(8);
    if (!/^[A-Za-z]:[\\/]/.test(decoded)) decoded = "/" + decoded;
  } else if (/^file:\/\//i.test(decoded)) {
    const rest = decoded.slice(7);
    decoded = /^[A-Za-z]:[\\/]/.test(rest) ? rest : `\\\\${rest.replace(/\//g, "\\")}`;
  }
  if (/^\/[A-Za-z]:[\\/]/.test(decoded)) decoded = decoded.slice(1);
  const isWin = /^[A-Za-z]:[\\/]/.test(decoded) || /^\\\\/.test(decoded) || /^%[A-Za-z]+%[\\/]/.test(decoded);
  const displayPath = isWin ? decoded.replace(/\//g, "\\") : decoded;
  const trimmedEnd = displayPath.replace(/[\\/]+$/, "");
  const parts = trimmedEnd.split(/[\\/]/).filter(Boolean);
  const basename = parts.length ? parts[parts.length - 1] : displayPath;
  const looksDir = /[\\/]$/.test(displayPath) || (parts.length > 0 && !/\.[A-Za-z0-9]{1,12}$/.test(basename));
  return { displayPath, basename, lineLabel, looksDir };
}

function renderFileLinkHTML(label, rawHref, { isInlineCode = false } = {}) {
  const info = decodePathDisplay(rawHref);
  const tip = `${t("reveal_in_explorer")}: ${info.displayPath}`;
  const iconName = info.looksDir ? "folder" : "file-text";
  if (isInlineCode) {
    return `<a class="md-path-code" href="#reveal" data-reveal-path="${escAttr(rawHref)}" title="${escAttr(tip)}">${ico(iconName, "md-path-ico")}<span>${esc(label)}</span></a>`;
  }
  const rawLabel = String(label || "").trim();
  const shown = rawLabel && !/^file:\/\//i.test(rawLabel) ? rawLabel : (info.basename || info.displayPath);
  const showLine = info.lineLabel && !shown.includes(info.lineLabel.replace(/^[:L]/, ""));
  const lineHtml = showLine ? `<span class="md-file-line">${esc(info.lineLabel)}</span>` : "";
  return `<a class="md-file-link" href="#reveal" data-reveal-path="${escAttr(rawHref)}" title="${escAttr(tip)}">${ico(iconName, "md-file-ico")}<span class="md-file-name">${esc(shown)}</span>${lineHtml}</a>`;
}

function renderWebLinkHTML(label, url) {
  if (!/^(?:https?:\/\/|mailto:)/i.test(url)) return esc(label || url);
  const shown = label || url;
  return `<a class="md-link" href="${escAttr(url)}" target="_blank" rel="noopener noreferrer" title="${escAttr(url)}"><span>${esc(shown)}</span>${ico("external", "md-link-ext")}</a>`;
}

function trimTrailingLinkPunct(url) {
  let clean = url;
  let tail = "";
  while (clean.length > 1) {
    const ch = clean[clean.length - 1];
    if (/[.,;:!?]/.test(ch)) {
      clean = clean.slice(0, -1);
      tail = ch + tail;
      continue;
    }
    if (ch === ")" && (clean.split("(").length - 1) < (clean.split(")").length - 1)) {
      clean = clean.slice(0, -1);
      tail = ch + tail;
      continue;
    }
    if (ch === "]" && (clean.split("[").length - 1) < (clean.split("]").length - 1)) {
      clean = clean.slice(0, -1);
      tail = ch + tail;
      continue;
    }
    break;
  }
  return [clean, tail];
}

const MATH_CACHE = new Map();
let katexLoadPromise = null;
function hydrateRawMath(root = document) {
  if (typeof window === "undefined" || !window.katex?.renderToString || typeof root?.querySelectorAll !== "function") return;
  const nodes = root.querySelectorAll(".md-math.is-raw");
  for (let i = 0; i < nodes.length; i++) {
    const el = nodes[i];
    const tex = el.dataset?.tex || "";
    if (!tex) continue;
    const display = el.dataset?.display === "1";
    const cacheKey = (display ? "D:" : "I:") + tex;
    let inner = MATH_CACHE.get(cacheKey);
    if (!inner) {
      try {
        inner = window.katex.renderToString(tex, {
          displayMode: display,
          throwOnError: false,
          strict: "ignore",
          trust: false,
          output: "html",
          maxSize: 40,
          maxExpand: 2000,
        });
      } catch {
        continue;
      }
      if (!inner) continue;
      while (MATH_CACHE.size >= 1500) {
        MATH_CACHE.delete(MATH_CACHE.keys().next().value);
      }
      MATH_CACHE.set(cacheKey, inner);
    }
    el.innerHTML = inner;
    el.classList.remove("is-raw");
  }
}
function ensureKatexLoaded() {
  if (window.katex?.renderToString) return;
  if (katexLoadPromise) return;
  if (typeof document === "undefined" || !document.head || typeof document.createElement !== "function") return;
  katexLoadPromise = new Promise((resolve) => {
    if (!document.querySelector?.('link[href="/static/vendor/katex/katex.min.css"]')) {
      const link = document.createElement("link");
      link.rel = "stylesheet";
      link.href = "/static/vendor/katex/katex.min.css";
      document.head.appendChild(link);
    }
    const script = document.createElement("script");
    script.src = "/static/vendor/katex/katex.min.js";
    script.async = true;
    script.onload = () => {
      MD_CACHE.clear();
      mdCacheChars = 0;
      hydrateRawMath();
      resolve(true);
    };
    script.onerror = () => {
      katexLoadPromise = null;
      resolve(false);
    };
    document.head.appendChild(script);
  });
}
function renderMathHTML(rawTex, display) {
  const tex = String(rawTex || "").trim();
  if (!tex) return "";
  const cacheKey = (display ? "D:" : "I:") + tex;
  let inner = MATH_CACHE.get(cacheKey);
  if (inner === undefined) {
    if (window.katex?.renderToString) {
      try {
        inner = window.katex.renderToString(tex, {
          displayMode: !!display,
          throwOnError: false,
          strict: "ignore",
          trust: false,
          output: "html",
          maxSize: 40,
          maxExpand: 2000,
        });
      } catch {
        inner = null;
      }
      if (inner != null) {
        while (MATH_CACHE.size >= 1500) {
          MATH_CACHE.delete(MATH_CACHE.keys().next().value);
        }
        MATH_CACHE.set(cacheKey, inner);
      }
    } else {
      inner = null;
      ensureKatexLoaded();
    }
  }
  const cls = display ? "md-math is-display" : "md-math";
  if (inner == null) {
    const shown = display ? `$$${tex}$$` : `$${tex}$`;
    return `<span class="${cls} is-raw" data-tex="${escAttr(tex)}"${display ? ' data-display="1"' : ""}><code class="inline">${esc(shown)}</code></span>`;
  }
  return `<span class="${cls}" data-tex="${escAttr(tex)}"${display ? ' data-display="1"' : ""}>${inner}</span>`;
}

function looksLikeInlineMath(body) {
  if (!body || /^\s|\s$/.test(body)) return false;
  if (/^\d+(?:[.,]\d+)?$/.test(body)) return false;
  if (/^\d[\d.,]*\s*(?:[kKmMbB]|USD|usd|руб|грн)?$/.test(body)) return false;
  return true;
}

const RE_INLINE_SPECIAL = /[`$\\*_~\]]|:\/\/|:\\|~\//;
const RE_INLINE_CODE = /``([^`\n]+?)``|`([^`\n]+?)`/g;
const RE_ESC_DOLLAR = /\\\$/g;
const RE_MATH_DD = /\$\$([^\n]+?)\$\$/g;
const RE_MATH_BRK = /\\\[([^\n]+?)\\\]/g;
const RE_MATH_PAR = /\\\(([^\n]+?)\\\)/g;
const RE_MATH_INL = /(^|[^\\$\w])\$([^$\n]+?)\$(?![\w$])/g;
const RE_MD_LINK = /\[([^\]\n]+)\]\((?:<([^>\n]+)>|((?:file:\/\/\/?|[A-Za-z]:[\\/]|~[\\/]|%(?:USERPROFILE|APPDATA|LOCALAPPDATA|TEMP|TMP)%[\\/])[^)\n]+)|((?:[^()\s]|\([^()\s]*\))+))\)/g;
const RE_WEB_SCHEME = /^(?:https?:\/\/|mailto:)/i;
const RE_FILE_REF = /^[.\w/-]+\.[A-Za-z0-9]{1,12}(?:(?:#L?\d+(?:-L?\d+)?)|(?::\d+(?:[-:]\d+)?))?$/;
const RE_FILE_URL_TEST = /file:\/\//i;
const RE_HTTP_URL_TEST = /https?:\/\//i;
const RE_FILE_URL = /\bfile:\/\/\/?[^\s<>()\[\]"'`,;]+/gi;
const RE_HTTP_URL = /\bhttps?:\/\/[^\s<>()\[\]"'`]+/gi;
const RE_BARE_PATH = /(^|[\s([{"'])([A-Za-z]:\\[^\s<>()\[\]"'`,;*?|]+|~[\\/][^\s<>()\[\]"'`,;*?|]+|%(?:USERPROFILE|APPDATA|LOCALAPPDATA|TEMP|TMP)%\\[^\s<>()\[\]"'`,;*?|]+)/gi;
const RE_BOLD_ITALIC = /\*\*\*([^\s*](?:[^*\n]*[^\s*])?)\*\*\*/g;
const RE_BOLD_STAR = /\*\*([^\s*](?:[^*\n]*[^\s*])?)\*\*/g;
const RE_BOLD_UNDER = /(^|[^\w])__([^\s_](?:[^_\n]*[^\s_])?)__(?=[^\w]|$)/g;
const RE_STRIKE = /~~([^\s~](?:[^~\n]*[^\s~])?)~~/g;
const RE_ITALIC_STAR = /(^|[^*\w])\*([^\s*](?:[^*\n]*[^\s*])?)\*(?![*\w])/g;
const RE_ITALIC_UNDER = /(^|[^\w])_([^\s_](?:[^_\n]*[^\s_])?)_(?=[^\w]|$)/g;
const RE_IN_TOK = /\x00IN(\d+)\x00/g;

function fmtInline(rawLine) {
  if (!rawLine) return "";
  let s = String(rawLine);
  if (s.length > 8000 || !RE_INLINE_SPECIAL.test(s)) return esc(s);
  const inlines = [];
  const stash = (html) => {
    const id = inlines.length;
    inlines.push(html);
    return `\x00IN${id}\x00`;
  };

  if (s.includes("`")) {
    s = s.replace(RE_INLINE_CODE, (_, dbl, sgl) => {
      const codeText = dbl !== undefined ? dbl.trim() : sgl;
      if (isLocalPathTarget(codeText)) {
        return stash(renderFileLinkHTML(codeText, codeText, { isInlineCode: true }));
      }
      return stash(`<code class="inline">${esc(codeText)}</code>`);
    });
  }

  const hasDollar = s.includes("$");
  const hasBackslash = s.includes("\\");
  if (hasDollar || hasBackslash) {
    if (hasBackslash && hasDollar) s = s.replace(RE_ESC_DOLLAR, () => stash("$"));
    if (hasDollar && s.includes("$$")) {
      s = s.replace(RE_MATH_DD, (full, tex) => (tex.trim() ? stash(renderMathHTML(tex, true)) : full));
    }
    if (hasBackslash && s.includes("\\[")) {
      s = s.replace(RE_MATH_BRK, (full, tex) => (tex.trim() ? stash(renderMathHTML(tex, true)) : full));
    }
    if (hasBackslash && s.includes("\\(")) {
      s = s.replace(RE_MATH_PAR, (full, tex) => (tex.trim() ? stash(renderMathHTML(tex, false)) : full));
    }
    if (hasDollar && s.includes("$")) {
      s = s.replace(RE_MATH_INL, (full, lead, tex) => {
        if (!looksLikeInlineMath(tex)) return full;
        return lead + stash(renderMathHTML(tex, false));
      });
    }
  }

  if (s.includes("](") && s.includes(")")) {
    s = s.replace(RE_MD_LINK, (full, label, angleTarget, pathTarget, stdTarget) => {
      const target = (angleTarget || pathTarget || stdTarget || "").trim();
      if (!target) return full;
      if (isLocalPathTarget(target)) return stash(renderFileLinkHTML(label, target));
      if (RE_WEB_SCHEME.test(target)) return stash(renderWebLinkHTML(label, target));
      if (RE_FILE_REF.test(target)) {
        return stash(`<span class="md-file-ref" title="${escAttr(target)}">${ico("file-text", "md-file-ico")}<span class="md-file-name">${esc(label)}</span></span>`);
      }
      return full;
    });
  }

  if (s.includes("://")) {
    if (RE_FILE_URL_TEST.test(s)) {
      s = s.replace(RE_FILE_URL, (match) => {
        const [clean, tail] = trimTrailingLinkPunct(match);
        return stash(renderFileLinkHTML("", clean)) + tail;
      });
    }
    if (RE_HTTP_URL_TEST.test(s)) {
      s = s.replace(RE_HTTP_URL, (match) => {
        const [clean, tail] = trimTrailingLinkPunct(match);
        return stash(renderWebLinkHTML(clean, clean)) + tail;
      });
    }
  }

  if (s.includes(":\\") || s.includes("~/") || s.includes("~\\") || s.includes("%\\")) {
    s = s.replace(RE_BARE_PATH, (full, lead, pathMatch) => {
      const [clean, tail] = trimTrailingLinkPunct(pathMatch);
      if (!isLocalPathTarget(clean)) return full;
      return lead + stash(renderFileLinkHTML(clean, clean)) + tail;
    });
  }

  s = esc(s);
  const hasStar = s.includes("*");
  const hasUnder = s.includes("_");
  if (hasStar) {
    if (s.includes("***")) s = s.replace(RE_BOLD_ITALIC, "<strong><em>$1</em></strong>");
    if (s.includes("**")) s = s.replace(RE_BOLD_STAR, "<strong>$1</strong>");
  }
  if (hasUnder && s.includes("__")) {
    s = s.replace(RE_BOLD_UNDER, "$1<strong>$2</strong>");
  }
  if (s.includes("~~")) {
    s = s.replace(RE_STRIKE, "<del>$1</del>");
  }
  if (hasStar && s.includes("*")) {
    s = s.replace(RE_ITALIC_STAR, "$1<em>$2</em>");
  }
  if (hasUnder && s.includes("_")) {
    s = s.replace(RE_ITALIC_UNDER, "$1<em>$2</em>");
  }

  if (!inlines.length) return s;
  return s.replace(RE_IN_TOK, (tok, idx) => inlines[Number(idx)] ?? tok);
}

function splitTableRow(line) {
  let s = line.trim();
  if (s.startsWith("|")) s = s.slice(1);
  if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
  const cells = [];
  let cur = "";
  let inCode = false;
  let inMath = false;
  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (ch === "\\" && i + 1 < s.length && s[i + 1] === "|") {
      cur += "|";
      i++;
      continue;
    }
    if (ch === "`" && !inMath) {
      inCode = !inCode;
      cur += ch;
      continue;
    }
    if (ch === "$" && !inCode && s[i - 1] !== "\\") {
      if (inMath) {
        inMath = false;
      } else {
        const next = s[i + 1] || "";
        const closeAt = s.indexOf("$", i + 1);
        if (closeAt > i + 1 && next && !/[\s\d$]/.test(next) && s.slice(i + 1, closeAt).includes("|")) inMath = true;
      }
      cur += ch;
      continue;
    }
    if (ch === "|" && !inCode && !inMath) {
      cells.push(cur.trim());
      cur = "";
      continue;
    }
    cur += ch;
  }
  cells.push(cur.trim());
  return cells;
}

function parseTableSeparator(line) {
  if (!line || !line.includes("|") && !/^\s*:?-{2,}:?\s*$/.test(line)) return null;
  const cells = splitTableRow(line);
  if (!cells.length) return null;
  const aligns = [];
  for (const c of cells) {
    if (!/^:?-+:?$/.test(c)) return null;
    if (c.startsWith(":") && c.endsWith(":")) aligns.push("center");
    else if (c.endsWith(":")) aligns.push("right");
    else if (c.startsWith(":")) aligns.push("left");
    else aligns.push("");
  }
  return aligns;
}

function renderCodeBlockHTML(lang, rawCode) {
  const cleanCode = rawCode.replace(/\n$/, "");
  const lowerLang = (lang || "").toLowerCase();
  let innerHtml;
  if ((lowerLang === "diff" || lowerLang === "patch") && cleanCode.length <= 24000) {
    const lines = cleanCode.split("\n");
    if (lines.length > 800) {
      innerHtml = esc(cleanCode);
    } else {
      innerHtml = lines.map((ln) => {
        if (ln.startsWith("+") && !ln.startsWith("+++")) return `<span class="cd-add">${esc(ln)}</span>`;
        if (ln.startsWith("-") && !ln.startsWith("---")) return `<span class="cd-del">${esc(ln)}</span>`;
        if (ln.startsWith("@@")) return `<span class="cd-hunk">${esc(ln)}</span>`;
        return esc(ln);
      }).join("\n");
    }
  } else {
    innerHtml = esc(cleanCode);
  }
  return `<div class="code-wrap"><div class="code-head"><span>${esc(lang || "code")}</span><button class="btn sm" data-act="copy-code">${ico("copy")}<span>${esc(t("copy"))}</span></button></div><pre class="codeblock">${innerHtml}</pre></div>`;
}

const MD_CACHE = new Map();
const MD_CACHE_MAX = 400;
const MD_CACHE_MAX_CHARS = 2400000;
let mdCacheChars = 0;
const MD_SIMPLE_CHECK = /[#>*_~`$|\[\]\\]|(?:^|\n)[ \t]*(?:[-+]\s|---|===|\d+[.)]\s)|:\/\/|:\\|~\//;
const RE_FENCE_OPEN = /^ {0,3}(`{3,}|~{3,})\s*([a-zA-Z0-9_+#.-]*)\s*$/;
const RE_FENCE_INLINE = /```([a-zA-Z0-9_+-]*)\s*([^`\n]+)```/g;
const RE_BLK_TOK = /^\x00BLK\d+\x00$/;
const RE_BLK_STRIP = /\n{0,2}(\x00BLK\d+\x00)\n{0,2}/g;
const RE_BLK_RESTORE = /\x00BLK(\d+)\x00/g;
const RE_LIST_LINE = /^(\s*)(?:([-*+])|(\d+)[.)])\s+(.*)$/;
const RE_HR_LINE = /^\s*(?:---+|\*\*\*+|___+)\s*$/;
const RE_HEADING_LINE = /^\s*(#{1,6})\s+(.+?)\s*#*$/;
const RE_QUOTE_LINE = /^\s*>\s?/;
const RE_CALLOUT_HEAD = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*)$/i;
const RE_TASK_ITEM = /^\[([ xX])\]\s+(.*)$/;
const RE_MATH_ONE_DD = /^\$\$((?:(?!\$\$)[\s\S])+)\$\$$/;
const RE_MATH_ONE_BRK = /^\\\[((?:(?!\\\])[\s\S])+)\\\]$/;
const RE_MATH_LANG = /^(?:math|katex)$/i;

function hashCacheStr(s) {
  let h1 = 0x811c9dc5;
  let h2 = 0x01000193;
  const len = s.length;
  for (let i = 0; i < len; i++) {
    const c = s.charCodeAt(i);
    h1 ^= c;
    h1 = Math.imul(h1, 0x01000193);
    h2 ^= c + ((i & 255) << 1);
    h2 = Math.imul(h2, 0x85ebca6b);
  }
  return `${(h1 >>> 0).toString(36)}:${(h2 >>> 0).toString(36)}`;
}

function mdCacheSet(key, raw, html) {
  const prev = MD_CACHE.get(key);
  if (prev !== undefined) {
    mdCacheChars -= prev.html.length;
    MD_CACHE.delete(key);
  }
  const addLen = html.length;
  while (MD_CACHE.size >= MD_CACHE_MAX || (mdCacheChars + addLen > MD_CACHE_MAX_CHARS && MD_CACHE.size > 0)) {
    const oldestKey = MD_CACHE.keys().next().value;
    const oldestVal = MD_CACHE.get(oldestKey);
    if (oldestVal !== undefined) mdCacheChars -= oldestVal.html.length;
    MD_CACHE.delete(oldestKey);
  }
  MD_CACHE.set(key, { raw, html });
  mdCacheChars += addLen;
}

function isFenceClose(line, chCode, minLen) {
  let idx = 0;
  const n = line.length;
  while (idx < n && idx < 3 && line.charCodeAt(idx) === 32) idx++;
  let count = 0;
  while (idx < n && line.charCodeAt(idx) === chCode) {
    count++;
    idx++;
  }
  if (count < minLen) return false;
  while (idx < n) {
    const c = line.charCodeAt(idx);
    if (c !== 32 && c !== 9 && c !== 13) return false;
    idx++;
  }
  return true;
}

function firstNonSpaceCode(line) {
  const n = line.length;
  for (let idx = 0; idx < n; idx++) {
    const c = line.charCodeAt(idx);
    if (c !== 32 && c !== 9) return c;
  }
  return 0;
}

function fmtMarkdown(raw) {
  if (!raw) return `<span class="empty">${esc(t("empty"))}</span>`;
  const rawStr = String(raw);
  const canCache = rawStr.length <= 18000;
  const cacheKey = canCache ? `${CUR_LANG}:${hashCacheStr(rawStr)}:${rawStr.length}` : "";
  if (canCache) {
    const cached = MD_CACHE.get(cacheKey);
    if (cached !== undefined && cached.raw === rawStr) {
      MD_CACHE.delete(cacheKey);
      MD_CACHE.set(cacheKey, cached);
      return cached.html;
    }
  }
  const normalized = rawStr.includes("\x00") || rawStr.includes("\r")
    ? rawStr.replace(/\x00/g, "").replace(/\r\n?/g, "\n")
    : rawStr;
  if (!MD_SIMPLE_CHECK.test(normalized)) {
    const fast = esc(normalized);
    if (canCache) mdCacheSet(cacheKey, rawStr, fast);
    return fast;
  }

  const blocks = [];
  const pushBlock = (html) => {
    const id = blocks.length;
    blocks.push(html);
    return `\x00BLK${id}\x00`;
  };

  const hasDisplayMath = normalized.includes("$$") || normalized.includes("\\[");
  const hasFence = normalized.includes("```") || normalized.includes("~~~");
  const rawLines = normalized.split("\n");
  const preLines = (!hasDisplayMath && !hasFence) ? rawLines : [];
  if (hasDisplayMath || hasFence) {
    let li = 0;
    while (li < rawLines.length) {
      const curLine = rawLines[li];
      if (hasDisplayMath && (curLine.includes("$$") || curLine.includes("\\["))) {
        const trimmedLine = curLine.trim();
        const oneLineDisplay = trimmedLine.match(RE_MATH_ONE_DD) || trimmedLine.match(RE_MATH_ONE_BRK);
        if (oneLineDisplay && oneLineDisplay[1].trim()) {
          preLines.push(pushBlock(renderMathHTML(oneLineDisplay[1], true)));
          li++;
          continue;
        }
        const dollarOpen = trimmedLine.startsWith("$$") && trimmedLine.indexOf("$$", 2) < 0;
        const bracketOpen = trimmedLine.startsWith("\\[") && !trimmedLine.includes("\\]");
        if (dollarOpen || bracketOpen) {
          const closer = dollarOpen ? "$$" : "\\]";
          const texLines = [trimmedLine.slice(2)];
          let lj = li + 1;
          let closed = false;
          while (lj < rawLines.length && lj - li <= 80) {
            const ln = rawLines[lj];
            const pos = ln.indexOf(closer);
            if (pos >= 0) {
              texLines.push(ln.slice(0, pos));
              closed = !ln.slice(pos + closer.length).trim();
              break;
            }
            texLines.push(ln);
            lj++;
          }
          if (closed && lj < rawLines.length) {
            const tex = texLines.join("\n");
            if (tex.trim()) {
              preLines.push(pushBlock(renderMathHTML(tex, true)));
              li = lj + 1;
              continue;
            }
          }
        }
      }
      if (hasFence && (curLine.includes("```") || curLine.includes("~~~"))) {
        const fenceOpen = curLine.match(RE_FENCE_OPEN);
        if (fenceOpen) {
          const marker = fenceOpen[1];
          const chCode = marker.charCodeAt(0);
          const len = marker.length;
          const lang = fenceOpen[2] || "";
          const codeLines = [];
          li++;
          while (li < rawLines.length) {
            if (isFenceClose(rawLines[li], chCode, len)) {
              li++;
              break;
            }
            codeLines.push(rawLines[li]);
            li++;
          }
          if (RE_MATH_LANG.test(lang) && codeLines.join("").trim()) {
            preLines.push(pushBlock(renderMathHTML(codeLines.join("\n"), true)));
            continue;
          }
          preLines.push(pushBlock(renderCodeBlockHTML(lang, codeLines.join("\n"))));
          continue;
        }
        preLines.push(curLine.includes("```") ? curLine.replace(RE_FENCE_INLINE, (_, lang, code) => pushBlock(renderCodeBlockHTML(lang, code))) : curLine);
        li++;
        continue;
      }
      preLines.push(curLine);
      li++;
    }
  }

  const outLines = [];
  let i = 0;
  const isBlockTok = (s) => s.charCodeAt(0) === 0 && RE_BLK_TOK.test(s);

  while (i < preLines.length) {
    const line = preLines[i];
    if (isBlockTok(line)) {
      outLines.push(line);
      i++;
      continue;
    }

    if (line.includes("|") && i + 1 < preLines.length) {
      const aligns = parseTableSeparator(preLines[i + 1]);
      if (aligns) {
        const headerCells = splitTableRow(line);
        if (headerCells.length === aligns.length || (headerCells.length >= 2 && aligns.length >= 2)) {
          const cols = Math.max(headerCells.length, aligns.length);
          const thHtml = Array.from({ length: cols }, (_, c) => {
            const al = aligns[c] ? ` style="text-align:${aligns[c]}"` : "";
            return `<th${al}>${fmtInline(headerCells[c] || "")}</th>`;
          }).join("");
          i += 2;
          const bodyRows = [];
          while (i < preLines.length) {
            const rowLine = preLines[i];
            if (!rowLine.trim() || !rowLine.includes("|") || isBlockTok(rowLine) || RE_HEADING_LINE.test(rowLine) || RE_HR_LINE.test(rowLine)) break;
            const cells = splitTableRow(rowLine);
            const tdHtml = Array.from({ length: cols }, (_, c) => {
              const al = aligns[c] ? ` style="text-align:${aligns[c]}"` : "";
              return `<td${al}>${fmtInline(cells[c] || "")}</td>`;
            }).join("");
            bodyRows.push(`<tr>${tdHtml}</tr>`);
            i++;
          }
          outLines.push(pushBlock(`<div class="md-table-wrap"><table class="md-table"><thead><tr>${thHtml}</tr></thead><tbody>${bodyRows.join("")}</tbody></table></div>`));
          continue;
        }
      }
    }

    const c0 = firstNonSpaceCode(line);

    if ((c0 === 45 || c0 === 42 || c0 === 95) && RE_HR_LINE.test(line)) {
      outLines.push(pushBlock('<hr class="md-hr">'));
      i++;
      continue;
    }

    if (c0 === 35) {
      const hm = line.match(RE_HEADING_LINE);
      if (hm) {
        const lvl = Math.min(hm[1].length, 4);
        outLines.push(pushBlock(`<h${lvl} class="md-h md-h${lvl}">${fmtInline(hm[2])}</h${lvl}>`));
        i++;
        continue;
      }
    }

    if (c0 === 62 && RE_QUOTE_LINE.test(line)) {
      const qLines = [];
      while (i < preLines.length && RE_QUOTE_LINE.test(preLines[i])) {
        qLines.push(preLines[i].replace(RE_QUOTE_LINE, ""));
        i++;
      }
      const alertMatch = qLines[0]?.match(RE_CALLOUT_HEAD);
      if (alertMatch) {
        const kind = alertMatch[1].toLowerCase();
        const iconMap = { note: "info", tip: "sparkles", important: "alert", warning: "warn", caution: "alert" };
        const restLines = alertMatch[2] ? [alertMatch[2], ...qLines.slice(1)] : qLines.slice(1);
        const bodyHtml = restLines.map((l) => fmtInline(l)).join("<br>");
        outLines.push(pushBlock(`<blockquote class="md-quote md-callout is-${kind}"><div class="md-callout-head">${ico(iconMap[kind] || "info")}<span>${esc(alertMatch[1].toUpperCase())}</span></div><div class="md-callout-body">${bodyHtml}</div></blockquote>`));
      } else {
        const bodyHtml = qLines.map((l) => fmtInline(l)).join("<br>");
        outLines.push(pushBlock(`<blockquote class="md-quote">${bodyHtml}</blockquote>`));
      }
      continue;
    }

    if (c0 === 45 || c0 === 42 || c0 === 43 || (c0 >= 48 && c0 <= 57)) {
      const lm = line.match(RE_LIST_LINE);
      if (lm) {
        const isOrdered = !!lm[3];
        const baseIndent = lm[1].length;
        const items = [];
        while (i < preLines.length) {
          const cur = preLines[i];
          const cm = cur.match(RE_LIST_LINE);
          if (!cm) break;
          const curIndent = cm[1].length;
          const curOrdered = !!cm[3];
          if (curIndent < baseIndent) break;
          if (curIndent === baseIndent && curOrdered !== isOrdered) break;
          const textPart = cm[4];
          const taskMatch = textPart.charCodeAt(0) === 91 ? textPart.match(RE_TASK_ITEM) : null;
          const isTask = !!taskMatch;
          let rendered;
          if (taskMatch) {
            const done = taskMatch[1].toLowerCase() === "x";
            rendered = `<span class="md-task${done ? " is-done" : ""}">${done ? ico("check") : ""}</span>${fmtInline(taskMatch[2])}`;
          } else {
            rendered = fmtInline(textPart);
          }
          if (curIndent > baseIndent && items.length) {
            items[items.length - 1].sub.push({ ordered: curOrdered, html: rendered, task: isTask });
          } else {
            items.push({ html: rendered, task: isTask, sub: [] });
          }
          i++;
        }
        const tag = isOrdered ? "ol" : "ul";
        const cls = isOrdered ? "md-list md-olist" : "md-list";
        const liHtml = items.map((it) => {
          const liOpen = it.task ? '<li class="md-task-item">' : "<li>";
          if (!it.sub.length) return `${liOpen}${it.html}</li>`;
          const subTag = it.sub[0].ordered ? "ol" : "ul";
          const subCls = it.sub[0].ordered ? "md-list md-olist" : "md-list";
          return `${liOpen}${it.html}<${subTag} class="${subCls}">${it.sub.map((s) => `${s.task ? '<li class="md-task-item">' : "<li>"}${s.html}</li>`).join("")}</${subTag}></li>`;
        }).join("");
        outLines.push(pushBlock(`<${tag} class="${cls}">${liHtml}</${tag}>`));
        continue;
      }
    }

    outLines.push(fmtInline(line));
    i++;
  }

  let joined = outLines.join("\n");
  if (blocks.length) {
    joined = joined.replace(RE_BLK_STRIP, "$1");
    joined = joined.replace(RE_BLK_RESTORE, (tok, idx) => blocks[Number(idx)] ?? tok);
  }
  if (canCache && ((typeof window !== "undefined" && window.katex?.renderToString) || !joined.includes("md-math is-raw"))) mdCacheSet(cacheKey, rawStr, joined);
  return joined;
}

const TOOL_TXT_CACHE = new Map();
const TOOL_TXT_CACHE_MAX = 150;
const TOOL_TXT_CACHE_MAX_CHARS = 1200000;
let toolTxtCacheChars = 0;
const RE_TOOL_QUOTED_PATH = /"([A-Za-z]:(?:\\\\|\\|\/)[^"\r\n]+)"/g;
const RE_TOOL_BARE_PATH = /(^|[\s([{'=:])([A-Za-z]:\\[^\s<>()\[\]"'`,;*?|]+|~[\\/][^\s<>()\[\]"'`,;*?|]+)/g;
const RE_TP_TOK = /\x00TP(\d+)\x00/g;

function toolTxtCacheSet(key, raw, html) {
  const prev = TOOL_TXT_CACHE.get(key);
  if (prev !== undefined) {
    toolTxtCacheChars -= prev.html.length;
    TOOL_TXT_CACHE.delete(key);
  }
  const addLen = html.length;
  while (TOOL_TXT_CACHE.size >= TOOL_TXT_CACHE_MAX || (toolTxtCacheChars + addLen > TOOL_TXT_CACHE_MAX_CHARS && TOOL_TXT_CACHE.size > 0)) {
    const oldestKey = TOOL_TXT_CACHE.keys().next().value;
    const oldestVal = TOOL_TXT_CACHE.get(oldestKey);
    if (oldestVal !== undefined) toolTxtCacheChars -= oldestVal.html.length;
    TOOL_TXT_CACHE.delete(oldestKey);
  }
  TOOL_TXT_CACHE.set(key, { raw, html });
  toolTxtCacheChars += addLen;
}

function fmtToolText(raw) {
  if (!raw) return `<span class="empty">${esc(t("empty"))}</span>`;
  const rawStr = String(raw);
  let s = rawStr.includes("\x00") ? rawStr.replace(/\x00/g, "") : rawStr;
  const origS = s;
  if (origS.length > 40000) return esc(origS);
  const hasFile = origS.includes("://") && RE_FILE_URL_TEST.test(origS);
  const hasQuotedPath = origS.includes('"') && (origS.includes(":\\") || origS.includes(":/"));
  const hasPath = origS.includes(":\\") || origS.includes("~/") || origS.includes("~\\");
  if (!hasFile && !hasQuotedPath && !hasPath) return esc(origS);
  const canCache = origS.length <= 18000;
  const cacheKey = canCache ? `${CUR_LANG}:${hashCacheStr(origS)}:${origS.length}` : "";
  if (canCache) {
    const cached = TOOL_TXT_CACHE.get(cacheKey);
    if (cached !== undefined && cached.raw === origS) {
      TOOL_TXT_CACHE.delete(cacheKey);
      TOOL_TXT_CACHE.set(cacheKey, cached);
      return cached.html;
    }
  }
  const tokens = [];
  const stash = (html) => {
    const id = tokens.length;
    tokens.push(html);
    return `\x00TP${id}\x00`;
  };

  if (hasFile) {
    s = s.replace(RE_FILE_URL, (match) => {
      const [clean, tail] = trimTrailingLinkPunct(match);
      const info = decodePathDisplay(clean);
      const tip = `${t("reveal_in_explorer")}: ${info.displayPath}`;
      return stash(`<a class="md-tool-path" href="#reveal" data-reveal-path="${escAttr(clean)}" title="${escAttr(tip)}">${esc(clean)}</a>`) + tail;
    });
  }

  if (hasQuotedPath) {
    s = s.replace(RE_TOOL_QUOTED_PATH, (full, inner) => {
      const unescaped = inner.replace(/\\\\/g, "\\");
      if (!isLocalPathTarget(unescaped)) return full;
      const info = decodePathDisplay(unescaped);
      const tip = `${t("reveal_in_explorer")}: ${info.displayPath}`;
      return `"${stash(`<a class="md-tool-path" href="#reveal" data-reveal-path="${escAttr(unescaped)}" title="${escAttr(tip)}">${esc(inner)}</a>`)}"`;
    });
  }

  if (hasPath) {
    s = s.replace(RE_TOOL_BARE_PATH, (full, lead, pathMatch) => {
      const [clean, tail] = trimTrailingLinkPunct(pathMatch);
      if (!isLocalPathTarget(clean)) return full;
      const info = decodePathDisplay(clean);
      const tip = `${t("reveal_in_explorer")}: ${info.displayPath}`;
      return lead + stash(`<a class="md-tool-path" href="#reveal" data-reveal-path="${escAttr(clean)}" title="${escAttr(tip)}">${esc(clean)}</a>`) + tail;
    });
  }

  s = esc(s);
  const result = tokens.length ? s.replace(RE_TP_TOK, (tok, idx) => tokens[Number(idx)] ?? tok) : s;
  if (canCache) toolTxtCacheSet(cacheKey, origS, result);
  return result;
}

async function revealLocalPath(rawPath) {
  if (!rawPath) return;
  if (!window.K1ttyDesktop?.revealPath) {
    toast(t("reveal_desktop_only"), "err");
    return;
  }
  try {
    await window.K1ttyDesktop.revealPath(rawPath);
  } catch (e) {
    toast(e?.message || String(e), "err");
  }
}

function convListSkeleton() {
  let html = "";
  for (let i = 0; i < 8; i++) {
    html += `<div class="skel-item"><div class="skel-bar skel-w90"></div><div class="skel-bar skel-w50"></div></div>`;
  }
  return html;
}

function feedSkeleton() {
  let html = "";
  for (let i = 0; i < 4; i++) {
    html += `<div class="skel-msg"><div class="skel-bar skel-w30"></div><div class="skel-bar skel-w90"></div><div class="skel-bar skel-w75"></div></div>`;
  }
  return html;
}

const SELECT_SCOPE = ".codeblock, .md-math.is-display, .md-table-wrap, .tool-body, .msg-body, .report-body, .preview-text, .diff-box, .unlocker-body, .rep-card";
const COPY_CHROME = "button, .code-head, .msg-actions, .clamp-bar, .md-expand-bar, .md-file-ico, .md-path-ico, .md-link-ext, .prov-path-ico, .md-callout-head svg, svg.ico";
let lastPointerTarget = null;

function selectionTouches(el) {
  const sel = window.getSelection?.();
  if (!sel || sel.isCollapsed || !sel.toString()) return false;
  try {
    return sel.containsNode(el, true);
  } catch {
    return false;
  }
}

function selectNodeContents(el) {
  if (!el) return false;
  const range = document.createRange();
  range.selectNodeContents(el);
  const sel = window.getSelection();
  sel.removeAllRanges();
  sel.addRange(range);
  return true;
}

function mathSource(mathEl) {
  const tex = mathEl.dataset.tex || "";
  return mathEl.dataset.display === "1" ? `\n$$${tex}$$\n` : `$${tex}$`;
}

function tidyCopyClone(root) {
  root.querySelectorAll(".md-math").forEach((m) => m.replaceWith(document.createTextNode(mathSource(m))));
  root.querySelectorAll(".katex").forEach((k) => {
    const ann = k.querySelector('annotation[encoding="application/x-tex"]');
    k.replaceWith(document.createTextNode(ann ? `$${ann.textContent}$` : k.textContent || ""));
  });
  root.querySelectorAll(COPY_CHROME).forEach((n) => n.remove());
  root.querySelectorAll(".md-task").forEach((n) => n.replaceWith(document.createTextNode(n.classList.contains("is-done") ? "[x] " : "[ ] ")));
}

function renderedText(root) {
  const host = document.createElement("div");
  host.className = "copy-host";
  host.style.cssText = "position:fixed;left:-100000px;top:0;width:900px;white-space:pre-wrap;opacity:0;pointer-events:none;";
  host.appendChild(root);
  document.body.appendChild(host);
  const text = host.innerText;
  host.remove();
  return text.replace(/\u00a0/g, " ").replace(/\n{3,}/g, "\n\n").replace(/^\n+|\n+$/g, "");
}

function serializeSelection() {
  const sel = window.getSelection?.();
  if (!sel || sel.isCollapsed || !sel.rangeCount) return null;
  const wrap = document.createElement("div");
  let needsCustom = false;
  for (let i = 0; i < sel.rangeCount; i++) {
    const range = sel.getRangeAt(i).cloneRange();
    const startEl = range.startContainer.nodeType === 1 ? range.startContainer : range.startContainer.parentElement;
    const endEl = range.endContainer.nodeType === 1 ? range.endContainer : range.endContainer.parentElement;
    const startMath = startEl?.closest?.(".md-math");
    const endMath = endEl?.closest?.(".md-math");
    if (startMath) range.setStartBefore(startMath);
    if (endMath) range.setEndAfter(endMath);
    const frag = range.cloneContents();
    if (frag.querySelector?.(".md-math, .katex, button, .code-head, .msg-actions, .md-task, svg")) needsCustom = true;
    if (startMath || endMath) needsCustom = true;
    if (i > 0) wrap.appendChild(document.createTextNode("\n"));
    wrap.appendChild(frag);
  }
  if (!needsCustom) return { text: sel.toString(), html: "", custom: false };
  tidyCopyClone(wrap);
  const html = wrap.innerHTML;
  return { text: renderedText(wrap), html, custom: true };
}

function serializeNode(node) {
  const clone = node.cloneNode(true);
  const holder = document.createElement("div");
  holder.appendChild(clone);
  tidyCopyClone(holder);
  return renderedText(holder);
}

function tableToMarkdown(table) {
  const rows = [...table.querySelectorAll("tr")].map((tr) => [...tr.children].map((cell) => serializeNode(cell).replace(/\n+/g, " ").replace(/\|/g, "\\|").trim()));
  if (!rows.length) return "";
  const cols = Math.max(...rows.map((r) => r.length));
  const line = (r) => `| ${Array.from({ length: cols }, (_, i) => r[i] || "").join(" | ")} |`;
  const out = [line(rows[0]), `| ${Array.from({ length: cols }, () => "---").join(" | ")} |`];
  for (const r of rows.slice(1)) out.push(line(r));
  return out.join("\n");
}

async function copyPlainText(text) {
  if (!text) return;
  try {
    if (window.K1ttyDesktop?.writeText) await window.K1ttyDesktop.writeText(text);
    else await navigator.clipboard.writeText(text);
    toast(t("tm_copied"), "ok");
  } catch (e) {
    toast(e?.message || String(e), "err");
  }
}

function isEditableTarget(el) {
  return !!el?.closest?.('input:not([type="button"]):not([type="checkbox"]):not([type="radio"]):not([type="range"]):not([type="color"]), textarea');
}

document.addEventListener("copy", (ev) => {
  if (isEditableTarget(document.activeElement)) return;
  const data = serializeSelection();
  if (!data || !data.custom || !ev.clipboardData) return;
  ev.preventDefault();
  ev.clipboardData.setData("text/plain", data.text);
  if (data.html) ev.clipboardData.setData("text/html", data.html);
});

document.addEventListener("pointermove", (ev) => { lastPointerTarget = ev.target; }, { passive: true, capture: true });

window.addEventListener("k1tty:selectall", () => {
  const sel = window.getSelection();
  const anchor = sel?.anchorNode ? (sel.anchorNode.nodeType === 1 ? sel.anchorNode : sel.anchorNode.parentElement) : null;
  const fromSel = !sel?.isCollapsed ? anchor?.closest?.(SELECT_SCOPE) : null;
  const fromPointer = lastPointerTarget?.closest?.(SELECT_SCOPE);
  const scope = fromSel || fromPointer;
  if (scope) {
    const already = !sel.isCollapsed && sel.toString().trim() === (scope.innerText || "").trim();
    if (!already) { selectNodeContents(scope); return; }
  }
  const modal = document.querySelector(".modal-bg.open .modal-body, .modal-bg.open .modal");
  if (modal) { selectNodeContents(modal); return; }
  const chat = $("#chatWrap");
  if (chat && !chat.classList.contains("hidden")) selectNodeContents($("#chatFeed"));
});

let textMenuActions = [];
let textMenuOpen = false;

function closeTextMenu() {
  if (!textMenuOpen) return;
  textMenuOpen = false;
  const menu = $("#textMenu");
  if (!menu || menu.classList.contains("hidden")) return;
  menu.classList.add("hidden");
  menu.innerHTML = "";
  textMenuActions = [];
}

function buildTextMenu(target) {
  const groups = [];
  const editable = isEditableTarget(target) ? target.closest("input, textarea") : null;
  if (editable) {
    const start = editable.selectionStart ?? 0;
    const end = editable.selectionEnd ?? 0;
    const picked = end > start ? editable.value.slice(start, end) : "";
    const g = [];
    if (picked && !editable.readOnly && !editable.disabled) {
      g.push({ icon: "scissors-cut", label: t("tm_cut"), run: async () => {
        await copyPlainText(picked);
        editable.focus();
        editable.setRangeText("", start, end, "end");
        editable.dispatchEvent(new Event("input", { bubbles: true }));
      } });
    }
    if (picked) g.push({ icon: "copy", label: t("tm_copy"), run: () => copyPlainText(picked) });
    if (editable.value) g.push({ icon: "text-select", label: t("tm_select_all"), run: () => { editable.focus(); editable.select(); } });
    if (g.length) groups.push(g);
    return groups;
  }

  const selData = serializeSelection();
  if (selData?.text?.trim()) groups.push([{ icon: "copy", label: t("tm_copy"), run: () => copyPlainText(selData.text) }]);

  const extra = [];
  const math = target.closest(".md-math");
  if (math?.dataset.tex) extra.push({ icon: "sigma", label: t("tm_copy_tex"), run: () => copyPlainText(math.dataset.tex) });
  const code = target.closest(".code-wrap");
  if (code) extra.push({ icon: "file-text", label: t("tm_copy_code"), run: () => copyPlainText(code.querySelector("pre")?.textContent || "") });
  const cell = target.closest(".md-table td, .md-table th");
  if (cell) {
    extra.push({ icon: "copy", label: t("tm_copy_cell"), run: () => copyPlainText(serializeNode(cell).trim()) });
    const table = cell.closest("table");
    extra.push({ icon: "layers", label: t("tm_copy_table"), run: () => copyPlainText(tableToMarkdown(table)) });
  }
  const link = target.closest("a.md-link[href]");
  if (link) extra.push({ icon: "link", label: t("tm_copy_link"), run: () => copyPlainText(link.getAttribute("href")) });
  const reveal = target.closest("[data-reveal-path]");
  if (reveal) {
    const raw = reveal.dataset.revealPath;
    extra.push({ icon: "folder", label: t("reveal_in_explorer"), run: () => revealLocalPath(raw) });
    extra.push({ icon: "clipboard", label: t("tm_copy_path"), run: () => copyPlainText(decodePathDisplay(raw).displayPath) });
  }
  if (extra.length) groups.push(extra);

  const block = target.closest("#chatFeed [data-key]");
  if (block) {
    const g = [];
    const body = block.querySelector(".msg-body, .tool-body");
    if (body) g.push({ icon: "text-select", label: t("tm_select_msg"), run: () => {
      hydrateToolBlock(block);
      const details = block.querySelector("details");
      if (details && !details.open) details.open = true;
      selectNodeContents(body);
    } });
    const rawText = block.__k1ttyFullText ?? block.__k1ttyItem?.text;
    if (rawText) g.push({ icon: "clipboard", label: t("tm_copy_msg"), run: () => copyPlainText(rawText) });
    if (g.length) groups.push(g);
  }

  const chat = $("#chatWrap");
  if (target.closest("#chatFeed") && chat && !chat.classList.contains("hidden")) {
    groups.push([{ icon: "check-square", label: t("tm_select_all"), run: () => selectNodeContents($("#chatFeed")) }]);
  } else if (target.closest(SELECT_SCOPE + ", .modal-body")) {
    const scope = target.closest(SELECT_SCOPE + ", .modal-body");
    groups.push([{ icon: "check-square", label: t("tm_select_all"), run: () => selectNodeContents(scope) }]);
  }
  return groups;
}

function openTextMenu(x, y, groups) {
  const menu = $("#textMenu");
  if (!menu) return;
  textMenuActions = [];
  const parts = [];
  groups.forEach((g, gi) => {
    if (gi > 0) parts.push('<div class="ctx-sep"></div>');
    for (const item of g) {
      const idx = textMenuActions.push(item) - 1;
      parts.push(`<button type="button" class="ctx-item" role="menuitem" data-tm="${idx}">${ico(item.icon)}<span>${esc(item.label)}</span></button>`);
    }
  });
  menu.innerHTML = parts.join("");
  menu.classList.remove("hidden");
  textMenuOpen = true;
  const mw = menu.offsetWidth || 220;
  const mh = menu.offsetHeight || 160;
  menu.style.left = Math.max(8, Math.min(x, window.innerWidth - mw - 8)) + "px";
  menu.style.top = Math.max(8, Math.min(y, window.innerHeight - mh - 8)) + "px";
}

document.addEventListener("contextmenu", (ev) => {
  if (ev.target.closest("#textMenu, #ctxMenu")) return;
  if (ev.target.closest("#convList .conv-item")) { closeTextMenu(); return; }
  const groups = buildTextMenu(ev.target);
  if (!groups.length) { closeTextMenu(); return; }
  closeCtxMenu();
  openTextMenu(ev.clientX, ev.clientY, groups);
});

$("#textMenu")?.addEventListener("mousedown", (ev) => ev.preventDefault());
$("#textMenu")?.addEventListener("click", (ev) => {
  const btn = ev.target.closest("[data-tm]");
  if (!btn) return;
  ev.stopPropagation();
  const action = textMenuActions[Number(btn.dataset.tm)];
  closeTextMenu();
  action?.run();
});
document.addEventListener("mousedown", (ev) => { if (textMenuOpen && !ev.target.closest("#textMenu")) closeTextMenu(); }, true);
document.addEventListener("keydown", (ev) => { if (textMenuOpen && ev.key === "Escape") closeTextMenu(); });
window.addEventListener("blur", closeTextMenu);
window.addEventListener("resize", () => { if (textMenuOpen) closeTextMenu(); }, { passive: true });
document.addEventListener("scroll", () => { if (textMenuOpen) closeTextMenu(); }, { capture: true, passive: true });

const STATE = {
  providers: {},
  allConvs: [],
  backupsSummary: null,
  settings: { auto_backup: true },
  filterProv: "all",
  searchQuery: "",
  active: null,
  showSys: false,
  cursor: null,
  loadedMsgs: 0,
  loadingThreadToken: 0,
};

function isMobile() { return window.innerWidth <= 900; }

let drawerDesktopOpen = !$("#appRoot").classList.contains("drawer-collapsed");
let drawerMobileOpen = $("#appRoot").classList.contains("drawer-mobile-open");
let drawerMobileMode = isMobile();
let drawerCloseTimer = 0;
let drawerResizeFrame = 0;
let drawerClosingFocus = null;

function drawerMotionReduced() {
  if (window.K1ttyAppearance?.isReducedMotion) return window.K1ttyAppearance.isReducedMotion();
  const mode = document.documentElement.dataset.motion;
  return mode ? mode === "reduced" : !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

function syncDrawerAccessibility(open) {
  const drawer = $("#drawer");
  drawer.inert = !open;
  drawer.setAttribute("aria-hidden", String(!open));
  $("#drawerOpenBtn").setAttribute("aria-expanded", String(open));
  $("#drawerOpenBtn").setAttribute("aria-controls", "drawer");
  $("#drawerCloseBtn").setAttribute("aria-controls", "drawer");
}

function cancelDrawerClose() {
  clearTimeout(drawerCloseTimer);
  drawerCloseTimer = 0;
  $("#appRoot").classList.remove("drawer-closing");
}

function finishDrawerClose() {
  if (drawerDesktopOpen || drawerMobileMode) return;
  cancelDrawerClose();
  $("#appRoot").classList.add("drawer-collapsed");
  syncDrawerAccessibility(false);
  if (drawerClosingFocus && (document.activeElement === document.body || $("#drawer").contains(document.activeElement))) {
    $("#drawerOpenBtn").focus({ preventScroll: true });
  }
  drawerClosingFocus = null;
}

function syncDrawerViewport() {
  const mobile = isMobile();
  if (mobile === drawerMobileMode) return;
  const focusedInside = $("#drawer").contains(document.activeElement);
  const focusedOpener = document.activeElement === $("#drawerOpenBtn");
  cancelDrawerClose();
  drawerClosingFocus = null;
  drawerMobileMode = mobile;
  drawerMobileOpen = false;
  const root = $("#appRoot");
  root.classList.remove("drawer-mobile-open");
  root.classList.toggle("drawer-collapsed", !drawerDesktopOpen);
  const open = mobile ? drawerMobileOpen : drawerDesktopOpen;
  syncDrawerAccessibility(open);
  if (!open && focusedInside) $("#drawerOpenBtn").focus({ preventScroll: true });
  else if (open && focusedOpener) $("#drawerCloseBtn").focus({ preventScroll: true });
}

function toggleDrawer(force) {
  syncDrawerViewport();
  const root = $("#appRoot");
  if (drawerMobileMode) {
    drawerMobileOpen = force !== undefined ? !!force : !drawerMobileOpen;
    const focusedInside = $("#drawer").contains(document.activeElement);
    root.classList.toggle("drawer-mobile-open", drawerMobileOpen);
    syncDrawerAccessibility(drawerMobileOpen);
    if (!drawerMobileOpen && focusedInside) $("#drawerOpenBtn").focus({ preventScroll: true });
    else if (drawerMobileOpen && !focusedInside) $("#drawerCloseBtn").focus({ preventScroll: true });
    return;
  }
  const open = force !== undefined ? !!force : !drawerDesktopOpen;
  if (open === drawerDesktopOpen) return;
  drawerDesktopOpen = open;
  if (open) {
    const restoreFocus = drawerClosingFocus;
    const focusedOpener = document.activeElement === $("#drawerOpenBtn");
    cancelDrawerClose();
    drawerClosingFocus = null;
    root.classList.remove("drawer-collapsed");
    syncDrawerAccessibility(true);
    if (focusedOpener) $("#drawerCloseBtn").focus({ preventScroll: true });
    else if (restoreFocus?.isConnected && document.activeElement === document.body) restoreFocus.focus({ preventScroll: true });
    return;
  }
  drawerClosingFocus = $("#drawer").contains(document.activeElement) ? document.activeElement : null;
  syncDrawerAccessibility(false);
  if (drawerMotionReduced() || document.visibilityState === "hidden") { finishDrawerClose(); return; }
  root.classList.add("drawer-closing");
  drawerCloseTimer = setTimeout(finishDrawerClose, 200);
}

$(".drawer-inner").addEventListener("transitionend", (event) => {
  if (event.target === $(".drawer-inner") && event.propertyName === "opacity" && $("#appRoot").classList.contains("drawer-closing")) finishDrawerClose();
});
window.addEventListener("resize", () => {
  if (!drawerResizeFrame) drawerResizeFrame = requestAnimationFrame(() => { drawerResizeFrame = 0; syncDrawerViewport(); });
}, { passive: true });
window.addEventListener("k1tty:appearancechange", () => {
  if (drawerMotionReduced() && $("#appRoot").classList.contains("drawer-closing")) finishDrawerClose();
});
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden" && $("#appRoot").classList.contains("drawer-closing")) finishDrawerClose();
});
syncDrawerAccessibility(drawerMobileMode ? drawerMobileOpen : drawerDesktopOpen);

$("#drawerOpenBtn").onclick = () => toggleDrawer(true);
$("#drawerCloseBtn").onclick = () => toggleDrawer(false);
$("#drawerBackdrop").onclick = () => toggleDrawer(false);
$("#brandHome").onclick = () => showOverview();
$("#ovBackupsBtn").onclick = () => openBackups("all", null);
$("#ovBkExploreBtn")?.addEventListener("click", () => openBackups("all", null));
$("#ovBkCleanBtn")?.addEventListener("click", () => openDeleteAllBackups());
$("#ovAutoBackupToggle")?.addEventListener("change", (ev) => setAutoBackup(ev.target.checked));
$("#ovAutoRestartHubToggle")?.addEventListener("change", (ev) => setAutoRestartHub(ev.target.checked));
$("#bkAutoBackupToggle")?.addEventListener("change", (ev) => setAutoBackup(ev.target.checked));
$("#ovStats")?.addEventListener("click", (ev) => {
  if (ev.target.closest("[data-open-backups]")) openBackups("all", null);
});
$("#ovBkGrid")?.addEventListener("click", (ev) => {
  const card = ev.target.closest("[data-bk-prov]");
  if (!card) return;
  openBackups(card.dataset.bkProv, null);
});
$("#ovGenerateBtn")?.addEventListener("click", () => openGenerateModal());
$("#generateQuickBtn")?.addEventListener("click", () => openGenerateModal());
$("#ovImportBtn").onclick = () => openImportModal();
$("#importQuickBtn").onclick = () => openImportModal();
$("#winterBtn")?.addEventListener("click", () => {
  if (!window.K1ttyWinter) return;
  const on = window.K1ttyWinter.toggle();
  applyWinterUI();
  toast(t(on ? "toast_winter_on" : "toast_winter_off"), "ok");
});
$("#privacyBtn").onclick = () => setPrivacy(!PRIVACY_ON);
window.addEventListener("k1tty:languagechange", (event) => {
  setLang(event.detail?.language);
});

function selectProviderTab(prov) {
  STATE.filterProv = prov;
  const ctrl = $("#providerTabs");
  const idx = prov === "all" ? 0 : (PROV[prov]?.idx ?? 0);
  ctrl.style.setProperty("--col", String(idx % 3));
  ctrl.style.setProperty("--row", String(Math.floor(idx / 3)));
  $$(".seg-btn", ctrl).forEach((b) => {
    const act = b.dataset.prov === prov;
    b.classList.toggle("active", act);
    b.setAttribute("aria-selected", act ? "true" : "false");
  });
  renderSidebar();
  refreshStatusBadge();
}

const SIDEBAR_CHUNK = 120;
const expandedConvTrees = new Set();
let sidebarRows = [];
let sidebarRowHTML = null;
let sidebarRendered = 0;
let sidebarRowKeys = [];
const sidebarRowElMap = new Map();
const convByKeyMap = new Map();
const convChildrenByKeyMap = new Map();
let cachedTreeRootsAll = [];
const cachedTreeRootsByProv = new Map();
const cachedTreeChildrenMap = new Map();
let cachedConvsRef = null;
let cachedConvsLen = -1;
let cachedConvsHash = 0;
let cachedProvCounts = null;

function ensureConvIndex() {
  const convs = STATE.allConvs;
  if (convs === cachedConvsRef && convs.length === cachedConvsLen) return;
  cachedConvsRef = convs;
  cachedConvsLen = convs.length;
  convByKeyMap.clear();
  convChildrenByKeyMap.clear();
  cachedTreeRootsAll = [];
  cachedTreeRootsByProv.clear();
  cachedTreeChildrenMap.clear();
  const provCounts = { all: convs.length };
  for (const pid of PROV_ORDER) provCounts[pid] = 0;
  let h = 0x811c9dc5;
  const mixStr = (str) => {
    if (!str) return;
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 0x01000193);
    }
    h ^= 0x1f;
    h = Math.imul(h, 0x01000193);
  };
  for (let i = 0; i < convs.length; i++) {
    const c = convs[i];
    provCounts[c.provider] = (provCounts[c.provider] || 0) + 1;
    const key = c.__k1ttyKey || `${c.provider}:${c.id}`;
    c.__k1ttyKey = key;
    c.__k1ttyMtimeTs = Number(c.mtime_ts) || 0;
    if (c.__k1ttySearch === undefined) {
      c.__k1ttySearch = `${c.title || ""}\x1f${c.subtitle || ""}\x1f${c.id || ""}\x1f${c.parent_title || ""}\x1f${c.parent_id || ""}\x1f${c.agent_type || ""}`.toLowerCase();
    }
    convByKeyMap.set(key, c);
    if (c.parent_id) {
      const pkey = `${c.provider}:${c.parent_id}`;
      let kids = convChildrenByKeyMap.get(pkey);
      if (!kids) {
        kids = [];
        convChildrenByKeyMap.set(pkey, kids);
      }
      kids.push(c);
    }
    mixStr(c.provider);
    mixStr(c.id);
    mixStr(c.title);
    mixStr(c.parent_id);
    mixStr(c.badge);
    h ^= (Number(c.size) || 0) ^ c.__k1ttyMtimeTs ^ (c.is_subagent ? 1 : 0);
    h = Math.imul(h, 0x01000193);
  }
  const parentOf = new Map();
  for (let i = 0; i < convs.length; i++) {
    const c = convs[i];
    const key = c.__k1ttyKey;
    const pkey = c.parent_id ? `${c.provider}:${c.parent_id}` : "";
    if (pkey && pkey !== key && convByKeyMap.has(pkey)) {
      parentOf.set(key, pkey);
    }
  }
  for (let i = 0; i < convs.length; i++) {
    const c = convs[i];
    const key = c.__k1ttyKey;
    let pkey = parentOf.get(key);
    if (pkey) {
      let cur = pkey;
      const seen = new Set([key]);
      let cyclic = false;
      while (cur) {
        if (seen.has(cur)) {
          cyclic = true;
          break;
        }
        seen.add(cur);
        cur = parentOf.get(cur);
      }
      if (cyclic) pkey = "";
    }
    if (pkey) {
      let arr = cachedTreeChildrenMap.get(pkey);
      if (!arr) {
        arr = [];
        cachedTreeChildrenMap.set(pkey, arr);
      }
      arr.push(c);
    } else {
      cachedTreeRootsAll.push(c);
      let provRoots = cachedTreeRootsByProv.get(c.provider);
      if (!provRoots) {
        provRoots = [];
        cachedTreeRootsByProv.set(c.provider, provRoots);
      }
      provRoots.push(c);
    }
  }
  const byMtimeDesc = (a, b) => b.__k1ttyMtimeTs - a.__k1ttyMtimeTs;
  cachedTreeRootsAll.sort(byMtimeDesc);
  for (const arr of cachedTreeRootsByProv.values()) arr.sort(byMtimeDesc);
  for (const arr of cachedTreeChildrenMap.values()) arr.sort(byMtimeDesc);
  cachedConvsHash = h >>> 0;
  cachedProvCounts = provCounts;
}

function findConvByKey(provider, cid) {
  ensureConvIndex();
  return convByKeyMap.get(`${provider}:${cid}`) || null;
}

function getConvChildren(provider, cid) {
  ensureConvIndex();
  return convChildrenByKeyMap.get(`${provider}:${cid}`) || [];
}

function rebuildSidebarRowElMap(box) {
  sidebarRowElMap.clear();
  if (!box) return;
  for (const row of box.children) {
    const prov = row.dataset?.prov;
    const cid = row.dataset?.cid;
    if (prov && cid) sidebarRowElMap.set(`${prov}:${cid}`, row);
  }
}

function setConvListHTML(box, html) {
  if (box.__k1ttyHtml === html && box.firstElementChild && box.firstElementChild === box.__k1ttyFirst) return;
  box.innerHTML = html;
  box.__k1ttyHtml = html;
  box.__k1ttyFirst = box.firstElementChild;
  rebuildSidebarRowElMap(box);
}

function setConvListEmpty(box, text) {
  sidebarRows = [];
  sidebarRowHTML = null;
  sidebarRendered = 0;
  sidebarRowKeys = [];
  sidebarRowElMap.clear();
  sidebarActiveRowEl = null;
  box.innerHTML = `<div class="list-empty">${esc(text)}</div>`;
  box.__k1ttyHtml = null;
}

function convHitRowHTML(r, ctx) {
  const key = `${r.provider}:${r.cid}`;
  const isAct = key === ctx.activeKey;
  const isSel = multiSelectMode && selectedConvKeys.has(key);
  const pinIco = isPinned(r.provider, r.cid) ? ico("pin", "conv-pin-ico") : "";
  return `
        <div class="conv-item${isAct ? " active" : ""}${isSel ? " is-selected" : ""}" data-prov="${esc(r.provider)}" data-cid="${esc(r.cid)}" data-hit-key="${esc(r.key || "")}" data-hit-kind="${esc(r.kind || "")}" role="button" tabindex="0">
          ${multiSelectMode ? `<span class="conv-check" aria-hidden="true">${ico("check")}</span>` : ""}
          <span class="conv-ico">${aiImg(r.provider)}</span>
          <div class="conv-info">
            <div class="conv-title">${pinIco}${esc(r.title || r.cid)}</div>
            <div class="conv-snippet">${highlightSnippet(r.snippet || "", ctx.rawQ)}</div>
            <div class="conv-meta">
              <span>${esc(t("fulltext_hits", { n: r.hit_count || 1 }))}</span>
              <span>${esc(fmtShortMtime(r.mtime))}</span>
            </div>
          </div>
          <button class="conv-more" data-more="1" title="${ctx.actTip}" aria-label="${ctx.actTip}">
            ${ico("more")}
          </button>
        </div>`;
}

function toggleConvTree(key) {
  if (!key) return;
  if (expandedConvTrees.has(key)) expandedConvTrees.delete(key);
  else expandedConvTrees.add(key);
  renderSidebar();
}

function expandConvAncestors(provider, cid) {
  let changed = false;
  let cur = findConvByKey(provider, cid);
  const seen = new Set();
  while (cur?.parent_id && !seen.has(cur.parent_id)) {
    seen.add(cur.parent_id);
    const pkey = `${provider}:${cur.parent_id}`;
    if (!expandedConvTrees.has(pkey)) {
      expandedConvTrees.add(pkey);
      changed = true;
    }
    cur = findConvByKey(provider, cur.parent_id);
  }
  return changed;
}

function convRowHTML(entry, ctx) {
  const c = entry.conv || entry;
  const depth = entry.depth || 0;
  const childCount = entry.childCount || 0;
  const expanded = !!entry.expanded;
  const flatSearch = !!entry.flatSearch;
  const key = c.__k1ttyKey || `${c.provider}:${c.id}`;
  const isAct = key === ctx.activeKey;
  const isSel = multiSelectMode && selectedConvKeys.has(key);
  const pinIco = pinnedSet.has(key) ? ico("pin", "conv-pin-ico") : "";
  const isSub = !!c.is_subagent;
  const subTag = isSub ? `<span class="conv-agent-tag">${esc(t("subagent_tag"))}</span>` : "";
  const parentName = c.parent_title || c.parent_id || "";
  const showParentLine = depth === 0 && (isSub || (flatSearch && !!c.parent_id)) && !!parentName;
  const parentLine = showParentLine
    ? `<div class="conv-parent" title="${esc(parentName)}">${ico("git-branch")}<span>${esc(parentName)}</span></div>`
    : "";
  const treeToggle = childCount > 0
    ? `<button type="button" class="conv-tree-toggle${expanded ? " is-open" : ""}" data-tree-toggle="${esc(key)}" aria-expanded="${expanded ? "true" : "false"}" title="${esc(t("subagent_toggle_tree"))}">${ico("chev-right")}<span>${childCount}</span></button>`
    : "";
  const depthAttr = depth > 0 ? ` style="--tree-depth:${Math.min(depth, 3)}"` : "";
  const iconHtml = isSub ? ico("git-branch", "conv-sub-ico") : aiImg(c.provider);
  return `
      <div class="conv-item${isAct ? " active" : ""}${isSel ? " is-selected" : ""}${isSub ? " is-subagent" : ""}${depth > 0 ? " conv-child" : ""}"${depthAttr} data-prov="${esc(c.provider)}" data-cid="${esc(c.id)}" role="button" tabindex="0">
        ${multiSelectMode ? `<span class="conv-check" aria-hidden="true">${ico("check")}</span>` : ""}
        <span class="conv-ico">${iconHtml}</span>
        <div class="conv-info">
          <div class="conv-title">${pinIco}${esc(c.title)}</div>
          ${parentLine}
          <div class="conv-meta">
            ${treeToggle}
            ${subTag}
            <span>${fmtSize(c.size)}</span>
            <span class="conv-meta-dot" aria-hidden="true">·</span>
            <span>${esc(fmtShortMtime(c.mtime))}</span>
            ${c.badge && !isSub ? `<span class="conv-meta-dot" aria-hidden="true">·</span><span class="conv-sub">${esc(localizeBadge(c.badge))}</span>` : ""}
          </div>
        </div>
        <button class="conv-more" data-more="1" title="${ctx.actTip}" aria-label="${ctx.actTip}">
          ${ico("more")}
        </button>
      </div>`;
}

function renderSidebarRows(box, rows, rowHTML, ctx, keyOf) {
  const previous = sidebarRendered;
  const activeIndex = ctx.activeKey ? rows.findIndex((row) => keyOf(row) === ctx.activeKey) : -1;
  const count = Math.min(rows.length, Math.max(SIDEBAR_CHUNK, previous, activeIndex + 20));
  sidebarRows = rows;
  sidebarRowHTML = (row) => rowHTML(row, ctx);
  sidebarRowKeys = rows.map(keyOf);
  sidebarRendered = count;
  let html = "";
  for (let i = 0; i < count; i++) html += rowHTML(rows[i], ctx);
  setConvListHTML(box, html);
}

function appendSidebarRows() {
  const box = $("#convList");
  if (!box || !sidebarRowHTML || sidebarRendered >= sidebarRows.length) return;
  const prevLen = box.children.length;
  const end = Math.min(sidebarRows.length, sidebarRendered + SIDEBAR_CHUNK);
  let html = "";
  for (let i = sidebarRendered; i < end; i++) html += sidebarRowHTML(sidebarRows[i]);
  sidebarRendered = end;
  box.insertAdjacentHTML("beforeend", html);
  for (let i = prevLen; i < box.children.length; i++) {
    const row = box.children[i];
    const prov = row.dataset?.prov;
    const cid = row.dataset?.cid;
    if (prov && cid) sidebarRowElMap.set(`${prov}:${cid}`, row);
  }
  box.__k1ttyHtml = null;
  syncSidebarSelection();
  convListScrollbar?.update();
}

function maybeAppendSidebarRows() {
  const box = $("#convList");
  if (!box || sidebarRendered >= sidebarRows.length) return;
  const metrics = typeof convListScrollbar?.getMetrics === "function" ? convListScrollbar.getMetrics() : null;
  const sh = metrics?.sh > 0 ? metrics.sh : box.scrollHeight;
  const ch = metrics?.ch > 0 ? metrics.ch : box.clientHeight;
  if (box.scrollTop + ch > sh - 600) appendSidebarRows();
}

function computeSidebarFingerprint(rawQ) {
  ensureConvIndex();
  let h = cachedConvsHash || 0x811c9dc5;
  const mixStr = (str) => {
    if (!str) return;
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 0x01000193);
    }
    h ^= 0x1f;
    h = Math.imul(h, 0x01000193);
  };
  for (const k of pinnedSet) mixStr(k);
  for (const k of expandedConvTrees) mixStr(k);
  if (multiSelectMode) {
    for (const k of selectedConvKeys) mixStr(k);
  }
  return `${CUR_LANG}|${PRIVACY_ON ? 1 : 0}|${STATE.filterProv}|${rawQ}|${multiSelectMode ? 1 : 0}|${STATE.allConvs.length}|${pinnedSet.size}|${expandedConvTrees.size}|${selectedConvKeys.size}|${h >>> 0}`;
}

let sidebarActiveRowEl = null;

function renderSidebar() {
  ensureConvIndex();
  const counts = cachedProvCounts || { all: STATE.allConvs.length };
  for (const [k, v] of Object.entries(counts)) {
    const el = $("#cnt-" + k);
    if (el) {
      const next = String(v);
      if (el.textContent !== next) el.textContent = next;
    }
  }

  const box = $("#convList");
  const rawQ = STATE.searchQuery.trim();
  const q = rawQ.toLowerCase();
  const queryKey = `${fullTextMode ? 1 : 0}\x1f${STATE.filterProv}\x1f${rawQ}`;
  const queryChanged = box.__k1ttyQuery !== queryKey;
  if (queryChanged) {
    box.__k1ttyQuery = queryKey;
    sidebarRendered = 0;
  }
  if (!fullTextMode) {
    const fp = computeSidebarFingerprint(rawQ);
    if (box.__k1ttySidebarFp === fp && box.firstElementChild && box.firstElementChild === box.__k1ttyFirst) {
      syncSidebarSelection();
      syncBatchBar();
      return;
    }
    box.__k1ttySidebarFp = fp;
  } else {
    box.__k1ttySidebarFp = null;
  }
  const activeKey = STATE.active ? `${STATE.active.provider}:${STATE.active.id}` : "";
  const actTip = esc(t("actions"));

  if (fullTextMode) {
    if (rawQ.length < 2) {
      setConvListEmpty(box, t("fulltext_hint"));
      return;
    }
    if (fullTextLoading) {
      setConvListEmpty(box, t("fulltext_searching"));
      return;
    }
    const hits = fullTextResults.filter((r) => STATE.filterProv === "all" || r.provider === STATE.filterProv);
    if (!hits.length) {
      setConvListEmpty(box, t("no_dialogs"));
      return;
    }
    renderSidebarRows(box, hits, convHitRowHTML, { activeKey, actTip, rawQ }, (r) => `${r.provider}:${r.cid}`);
    syncSidebarSelection();
    syncBatchBar();
    if (queryChanged && typeof convListScrollbar?.reset === "function") convListScrollbar.reset();
    else convListScrollbar?.update();
    maybeAppendSidebarRows();
    return;
  }

  let rows;
  if (q) {
    const subTagLower = t("subagent_tag").toLowerCase();
    const subTagMatchesQ = subTagLower.includes(q) || "subagent".includes(q);
    const list = [];
    for (let i = 0; i < STATE.allConvs.length; i++) {
      const c = STATE.allConvs[i];
      if (STATE.filterProv !== "all" && c.provider !== STATE.filterProv) continue;
      const hay = c.__k1ttySearch !== undefined
        ? c.__k1ttySearch
        : (c.__k1ttySearch = `${c.title || ""}\x1f${c.subtitle || ""}\x1f${c.id || ""}\x1f${c.parent_title || ""}\x1f${c.parent_id || ""}\x1f${c.agent_type || ""}`.toLowerCase());
      if (!hay.includes(q) && !(c.is_subagent && subTagMatchesQ)) continue;
      list.push(c);
    }
    if (!list.length) {
      setConvListEmpty(box, t("no_dialogs"));
      syncBatchBar();
      return;
    }
    const sortConvs = (a, b) => {
      const pa = pinnedSet.has(a.__k1ttyKey || `${a.provider}:${a.id}`) ? 1 : 0;
      const pb = pinnedSet.has(b.__k1ttyKey || `${b.provider}:${b.id}`) ? 1 : 0;
      if (pa !== pb) return pb - pa;
      return (b.__k1ttyMtimeTs ?? (Number(b.mtime_ts) || 0)) - (a.__k1ttyMtimeTs ?? (Number(a.mtime_ts) || 0));
    };
    list.sort(sortConvs);
    rows = list.map((conv) => ({ conv, depth: 0, childCount: 0, expanded: false, flatSearch: true }));
  } else {
    const baseRoots = STATE.filterProv === "all"
      ? cachedTreeRootsAll
      : (cachedTreeRootsByProv.get(STATE.filterProv) || []);
    if (!baseRoots.length) {
      setConvListEmpty(box, t("no_dialogs"));
      syncBatchBar();
      return;
    }
    const orderWithPins = (arr) => {
      if (!pinnedSet.size || arr.length <= 1) return arr;
      let pinned = null;
      let rest = null;
      for (let i = 0; i < arr.length; i++) {
        const item = arr[i];
        if (pinnedSet.has(item.__k1ttyKey)) {
          if (!pinned) {
            pinned = [];
            rest = arr.slice(0, i);
          }
          pinned.push(item);
        } else if (rest) {
          rest.push(item);
        }
      }
      return pinned ? pinned.concat(rest) : arr;
    };
    const roots = orderWithPins(baseRoots);
    rows = [];
    const emit = (conv, depth) => {
      const key = conv.__k1ttyKey || `${conv.provider}:${conv.id}`;
      const rawKids = cachedTreeChildrenMap.get(key);
      const childCount = rawKids ? rawKids.length : 0;
      const expanded = childCount > 0 && expandedConvTrees.has(key);
      rows.push({ conv, depth, childCount, expanded, flatSearch: false });
      if (expanded) {
        const kids = orderWithPins(rawKids);
        for (let k = 0; k < childCount; k++) emit(kids[k], depth + 1);
      }
    };
    for (let r = 0; r < roots.length; r++) emit(roots[r], 0);
  }

  renderSidebarRows(box, rows, convRowHTML, { activeKey, actTip }, (entry) => entry.conv.__k1ttyKey || `${entry.conv.provider}:${entry.conv.id}`);
  syncSidebarSelection();
  syncBatchBar();
  if (queryChanged && typeof convListScrollbar?.reset === "function") convListScrollbar.reset();
  else convListScrollbar?.update();
  maybeAppendSidebarRows();
}

function syncSidebarSelection() {
  const box = $("#convList");
  if (!box) return;
  const active = STATE.active;
  const want = !!active && !active.readonlyBackup;
  let nextEl = null;
  if (want) {
    const key = `${active.provider}:${active.id}`;
    const mapped = sidebarRowElMap.get(key);
    if (mapped && mapped.parentElement === box) {
      nextEl = mapped;
    } else if (typeof CSS !== "undefined" && typeof CSS.escape === "function") {
      nextEl = box.querySelector(`.conv-item[data-prov="${CSS.escape(active.provider)}"][data-cid="${CSS.escape(active.id)}"]`);
      if (nextEl) sidebarRowElMap.set(key, nextEl);
    } else {
      for (const row of box.children) {
        if (row.dataset.prov === active.provider && row.dataset.cid === active.id) {
          nextEl = row;
          sidebarRowElMap.set(key, row);
          break;
        }
      }
    }
  }
  if (sidebarActiveRowEl && sidebarActiveRowEl !== nextEl) {
    sidebarActiveRowEl.classList.remove("active");
    sidebarActiveRowEl.removeAttribute("aria-current");
  }
  if (!sidebarActiveRowEl || sidebarActiveRowEl.parentElement !== box) {
    const staleActives = box.querySelectorAll(".conv-item.active");
    for (const row of staleActives) {
      if (row !== nextEl) {
        row.classList.remove("active");
        row.removeAttribute("aria-current");
      }
    }
  }
  if (nextEl) {
    if (!nextEl.classList.contains("active")) nextEl.classList.add("active");
    if (nextEl.getAttribute("aria-current") !== "true") nextEl.setAttribute("aria-current", "true");
  }
  sidebarActiveRowEl = nextEl;
}

function renderOverview() {
  const order = PROV_ORDER;
  const statsEl = $("#ovStats");
  const shareBarEl = $("#ovShareBar");
  const shareLegEl = $("#ovShareLegend");
  const gridEl = $("#provGrid");
  const recentEl = $("#ovRecent");
  const totalSizeEl = $("#ovTotalSize");
  const recentMetaEl = $("#ovRecentMeta");

  const byProv = {};
  let totalBytes = 0;
  let maxBytes = 0;
  for (const pid of order) byProv[pid] = { count: 0, bytes: 0 };
  for (const c of STATE.allConvs) {
    if (!byProv[c.provider]) continue;
    const sz = Number(c.size) || 0;
    byProv[c.provider].count += 1;
    byProv[c.provider].bytes += sz;
    totalBytes += sz;
    if (sz > maxBytes) maxBytes = sz;
  }

  const loadedProvs = order.filter((pid) => !!STATE.providers[pid]);
  const availCount = loadedProvs.filter((pid) => STATE.providers[pid].available).length;
  const blockedCount = loadedProvs.filter((pid) => STATE.providers[pid].blocked).length;
  const runningProcs = [];
  const runningNames = [];
  for (const pid of loadedProvs) {
    const st = STATE.providers[pid];
    const r = st.running;
    if (st.available && Array.isArray(r) && r.length) {
      runningProcs.push(...r);
      runningNames.push(PROV[pid].name);
    }
  }

  if (!loadedProvs.length) {
    if (statsEl.__k1ttyOvFp === "skeleton" && statsEl.firstElementChild) return;
    statsEl.__k1ttyOvFp = "skeleton";
    statsEl.innerHTML = [0, 1, 2, 3].map(() =>
      `<div class="ov-stat-card"><div class="skel-bar skel-w50"></div><div class="skel-bar skel-w30"></div></div>`
    ).join("");
    gridEl.innerHTML = order.map(() =>
      `<div class="skel-item"><div class="skel-bar skel-w50"></div><div class="skel-bar skel-w90"></div></div>`
    ).join("");
    recentEl.innerHTML = `<div class="skel-item"><div class="skel-bar skel-w75"></div><div class="skel-bar skel-w50"></div></div>`;
    return;
  }

  const bkSum = STATE.backupsSummary;
  const bkByProv = {};
  for (const pid of order) bkByProv[pid] = { count: 0, bytes: 0 };
  if (bkSum && Array.isArray(bkSum.providers)) {
    for (const p of bkSum.providers) {
      if (bkByProv[p.provider]) {
        bkByProv[p.provider] = { count: Number(p.count) || 0, bytes: Number(p.bytes) || 0 };
      }
    }
  }
  const bkTotalCount = Number(bkSum?.total_count) || 0;
  const bkTotalBytes = Number(bkSum?.total_bytes) || 0;
  const recent = STATE.allConvs.slice(0, 6);

  const fpParts = [
    CUR_LANG,
    PRIVACY_ON ? 1 : 0,
    STATE.allConvs.length,
    totalBytes,
    maxBytes,
    bkTotalCount,
    bkTotalBytes,
  ];
  for (const pid of order) {
    const st = STATE.providers[pid];
    const info = byProv[pid];
    const bk = bkByProv[pid];
    fpParts.push(
      pid,
      info.count,
      info.bytes,
      bk.count,
      bk.bytes,
      st ? (st.available ? 1 : 0) : -1,
      st?.blocked ? 1 : 0,
      st?.writable ? 1 : 0,
      Array.isArray(st?.running) ? st.running.join(",") : "",
      st?.appdata || "",
      st?.note || ""
    );
  }
  for (let i = 0; i < recent.length; i++) {
    const c = recent[i];
    fpParts.push(c.provider, c.id, c.title || "", c.mtime || "", c.size || 0);
  }
  const ovFp = fpParts.join("\x1f");
  if (statsEl.__k1ttyOvFp === ovFp && statsEl.firstElementChild) {
    applyAutoBackupUI();
    applyAutoRestartHubUI();
    return;
  }
  statsEl.__k1ttyOvFp = ovFp;

  const procSub = blockedCount > 0
    ? t("stat_busy_files")
    : (runningNames.length > 0 ? runningNames.join(", ") : t("stat_no_procs"));

  const procTone = blockedCount > 0 ? " is-err" : (runningProcs.length > 0 ? " is-ok" : "");
  const bkTone = bkTotalCount > 0 ? " is-accent" : "";

  statsEl.innerHTML = `
    <div class="ov-stat-card">
      <div class="ov-stat-top">
        <div class="ov-stat-label">${esc(t("stat_dialogs"))}</div>
        <span class="ov-stat-ico is-accent" aria-hidden="true">${ico("layers")}</span>
      </div>
      <div class="ov-stat-val">${STATE.allConvs.length}</div>
      <div class="ov-stat-sub">${esc(t("stat_storages", { a: availCount, b: order.length }))}</div>
    </div>
    <div class="ov-stat-card">
      <div class="ov-stat-top">
        <div class="ov-stat-label">${esc(t("stat_disk"))}</div>
        <span class="ov-stat-ico" aria-hidden="true">${ico("gauge")}</span>
      </div>
      <div class="ov-stat-val">${fmtSize(totalBytes)}</div>
      <div class="ov-stat-sub">${esc(maxBytes > 0 ? t("stat_largest", { v: fmtSize(maxBytes) }) : t("stat_no_files"))}</div>
    </div>
    <button type="button" class="ov-stat-card is-clickable" data-open-backups="1">
      <div class="ov-stat-top">
        <div class="ov-stat-label">${esc(t("stat_backups"))}</div>
        <span class="ov-stat-ico${bkTone}" aria-hidden="true">${ico("history")}</span>
      </div>
      <div class="ov-stat-val">${fmtSize(bkTotalBytes)}</div>
      <div class="ov-stat-sub">${esc(bkTotalCount > 0 ? t("stat_backups_sub", { n: bkTotalCount }) : t("stat_backups_empty"))}</div>
    </button>
    <div class="ov-stat-card${procTone}">
      <div class="ov-stat-top">
        <div class="ov-stat-label">${esc(t("stat_procs"))}</div>
        <span class="ov-stat-ico${procTone}" aria-hidden="true">${ico("app-window")}</span>
      </div>
      <div class="ov-stat-val">${runningProcs.length}</div>
      <div class="ov-stat-sub${blockedCount > 0 ? " is-err" : ""}">${esc(procSub)}</div>
    </div>`;

  if (totalSizeEl) totalSizeEl.textContent = fmtSize(totalBytes);

  const denom = totalBytes > 0 ? totalBytes : Math.max(1, STATE.allConvs.length);
  shareBarEl.innerHTML = order.map((pid) => {
    const val = totalBytes > 0 ? byProv[pid].bytes : byProv[pid].count;
    if (val <= 0) return "";
    const pct = (val / denom) * 100;
    return `<div class="share-seg prov-${pid}" style="width: ${pct.toFixed(2)}%" title="${PROV[pid].name}: ${fmtSize(byProv[pid].bytes)}"></div>`;
  }).join("");

  shareLegEl.innerHTML = order.map((pid) => {
    const b = byProv[pid].bytes;
    const rawPct = totalBytes > 0 ? (b / totalBytes) * 100 : 0;
    const pctTxt = b > 0 && rawPct < 1 ? "<1%" : `${Math.round(rawPct)}%`;
    return `
      <span class="share-leg-item">
        <span class="share-dot prov-${pid}"></span>
        <span>${PROV[pid].name}</span>
        <span class="share-leg-val">${fmtSize(b)} (${pctTxt})</span>
      </span>`;
  }).join("");

  gridEl.innerHTML = order.map((pid) => {
    const st = STATE.providers[pid] || { available: false, appdata: "", running: [] };
    const meta = PROV[pid];
    const info = byProv[pid];
    let dotCls = "ok";
    let statusTxt = t("status_ready");
    if (!st.available) {
      dotCls = "";
      statusTxt = t("status_not_found");
    } else if (st.blocked) {
      dotCls = "err";
      statusTxt = t("status_busy");
    } else if (st.running && st.running.length) {
      dotCls = "warn";
      statusTxt = t("status_active");
    } else if (!st.writable) {
      dotCls = "warn";
      statusTxt = t("status_ro");
    }
    const cleanNote = localizeProviderNote(st);
    const showNote = cleanNote && cleanNote.toLowerCase() !== statusTxt.toLowerCase();
    return `
      <button type="button" class="prov-row" data-filter-prov="${pid}">
        <span class="prov-row-ico">${aiImg(pid)}</span>
        <span class="prov-row-main">
          <span class="prov-row-top">
            <span class="prov-row-name">${meta.name}</span>
            <span class="prov-status${dotCls ? " is-" + dotCls : ""}"><span class="status-dot ${dotCls}"></span><span>${esc(statusTxt)}</span></span>
          </span>
          ${showNote ? `<span class="prov-row-note">${esc(cleanNote)}</span>` : ""}
          <span class="prov-row-path" data-reveal-path="${escAttr(st.appdata)}" title="${escAttr(t("reveal_in_explorer") + ": " + st.appdata)}">${ico("folder", "prov-path-ico")}<span>${esc(st.appdata)}</span></span>
        </span>
        <span class="prov-row-right">
          <span class="prov-row-nums">
            <span class="prov-row-cnt">${info.count}</span>
            <span class="prov-row-size">${fmtSize(info.bytes)}</span>
          </span>
          <span class="prov-row-arrow" aria-hidden="true">${ico("chev-right")}</span>
        </span>
      </button>`;
  }).join("");

  if (recentMetaEl) recentMetaEl.textContent = recent.length ? t("recent_of", { a: recent.length, b: STATE.allConvs.length }) : "";
  if (!recent.length) {
    recentEl.innerHTML = `<div class="list-empty">${esc(t("no_dialogs_yet"))}</div>`;
  } else {
    recentEl.innerHTML = recent.map((c) => `
      <button type="button" class="recent-row" data-open-prov="${esc(c.provider)}" data-open-cid="${esc(c.id)}">
        <span class="recent-ico">${aiImg(c.provider)}</span>
        <span class="recent-main">
          <div class="recent-title">${esc(c.title)}</div>
          <div class="recent-meta">${esc(c.mtime)}</div>
        </span>
        <span class="recent-size">${fmtSize(c.size)}</span>
        <span class="recent-arrow" aria-hidden="true">${ico("chev-right")}</span>
      </button>`).join("");
  }

  const bkMetaEl = $("#ovBkTotalMeta");
  const bkCleanBtn = $("#ovBkCleanBtn");
  const splitEl = $("#ovDiskSplit");
  const bkShareWrap = $("#ovBkShareWrap");
  const bkShareBar = $("#ovBkShareBar");
  const bkShareLeg = $("#ovBkShareLegend");
  const bkGridEl = $("#ovBkGrid");

  if (bkMetaEl) {
    bkMetaEl.textContent = bkTotalCount > 0
      ? `${fmtSize(bkTotalBytes)} · ${t("bk_count_lbl", { n: bkTotalCount })}`
      : fmtSize(0);
  }
  if (bkCleanBtn) {
    bkCleanBtn.classList.toggle("hidden", bkTotalCount <= 0);
  }
  applyAutoBackupUI();
  applyAutoRestartHubUI();

  if (splitEl) {
    const combined = totalBytes + bkTotalBytes;
    const chatPct = combined > 0 ? (totalBytes / combined) * 100 : 100;
    const bkPct = combined > 0 ? (bkTotalBytes / combined) * 100 : 0;
    const chatPctTxt = totalBytes > 0 && chatPct < 1 ? "<1%" : `${Math.round(chatPct)}%`;
    const bkPctTxt = bkTotalBytes > 0 && bkPct < 1 ? "<1%" : `${Math.round(bkPct)}%`;
    splitEl.innerHTML = `
      <div class="disk-split-head">
        <div class="disk-split-items">
          <span class="disk-split-item">
            <span class="disk-split-dot chats"></span>
            <span>${esc(t("disk_chats"))}</span>
            <span class="disk-split-val">${fmtSize(totalBytes)} (${chatPctTxt})</span>
          </span>
          <span class="disk-split-item">
            <span class="disk-split-dot backups"></span>
            <span>${esc(t("disk_backups"))}</span>
            <span class="disk-split-val">${fmtSize(bkTotalBytes)} (${bkPctTxt})</span>
          </span>
        </div>
        <span class="disk-split-total">${esc(t("disk_total", { v: fmtSize(combined) }))}</span>
      </div>
      <div class="disk-split-bar">
        ${totalBytes > 0 ? `<div class="disk-split-seg chats" style="width:${chatPct.toFixed(2)}%" title="${esc(t("disk_chats"))}: ${fmtSize(totalBytes)}"></div>` : ""}
        ${bkTotalBytes > 0 ? `<div class="disk-split-seg backups" style="width:${bkPct.toFixed(2)}%" title="${esc(t("disk_backups"))}: ${fmtSize(bkTotalBytes)}"></div>` : ""}
      </div>`;
  }

  if (bkShareWrap && bkShareBar && bkShareLeg) {
    bkShareWrap.classList.toggle("hidden", bkTotalBytes <= 0 && bkTotalCount <= 0);
    const bkDenom = bkTotalBytes > 0 ? bkTotalBytes : Math.max(1, bkTotalCount);
    bkShareBar.innerHTML = order.map((pid) => {
      const val = bkTotalBytes > 0 ? bkByProv[pid].bytes : bkByProv[pid].count;
      if (val <= 0) return "";
      const pct = (val / bkDenom) * 100;
      return `<div class="share-seg prov-${pid}" style="width: ${pct.toFixed(2)}%" title="${PROV[pid].name}: ${fmtSize(bkByProv[pid].bytes)}"></div>`;
    }).join("");
    bkShareLeg.innerHTML = order.map((pid) => {
      const b = bkByProv[pid].bytes;
      const c = bkByProv[pid].count;
      if (b <= 0 && c <= 0) return "";
      const rawPct = bkTotalBytes > 0 ? (b / bkTotalBytes) * 100 : 0;
      const pctTxt = b > 0 && rawPct < 1 ? "<1%" : `${Math.round(rawPct)}%`;
      return `
        <span class="share-leg-item">
          <span class="share-dot prov-${pid}"></span>
          <span>${PROV[pid].name}</span>
          <span class="share-leg-val">${fmtSize(b)} (${pctTxt})</span>
        </span>`;
    }).join("");
  }

  if (bkGridEl) {
    bkGridEl.innerHTML = order.filter((pid) => bkByProv[pid].count > 0 || bkByProv[pid].bytes > 0).map((pid) => {
      const info = bkByProv[pid];
      const cntTxt = info.count > 0 ? t("bk_count_lbl", { n: info.count }) : t("bk_none_short");
      return `
        <button type="button" class="ov-bk-card${info.count ? "" : " is-empty"}" data-bk-prov="${pid}">
          ${aiImg(pid)}
          <span class="ov-bk-card-name">${PROV[pid].name}</span>
          <span class="ov-bk-count">${esc(cntTxt)}</span>
          <span class="ov-bk-card-size">${fmtSize(info.bytes)}</span>
        </button>`;
    }).join("") || `<p class="ov-backup-empty">${esc(t("stat_backups_empty"))}</p>`;
  }
  overviewScrollbar?.update();
}

function showOverview() {
  STATE.loadingThreadToken++;
  threadJumpSeq++;
  resetThreadTransition();
  STATE.active = null;
  const feed = $("#chatFeed");
  if (feed) feed.innerHTML = "";
  feedRowMap.clear();
  selectableKeyList = [];
  selectableKeyIndex.clear();
  lastPointerTarget = null;
  document.body.classList.remove("view-chat");
  if (WS_READY) rpc("set_view", "all", {}).catch(() => {});
  history.replaceState(null, "", "#");
  $("#overviewPane").classList.remove("hidden");
  $("#chatWrap").classList.add("hidden");
  $("#subagentBanner")?.classList.add("hidden");
  $("#backupBanner").classList.add("hidden");
  subagentDrawerOpen = false;
  $("#threadStatusBtn").classList.add("hidden");
  $("#threadTokenPill")?.classList.add("hidden");
  $("#threadSlimBtn")?.classList.add("hidden");
  $("#threadFindBtn")?.classList.add("hidden");
  closeThreadSearch();
  $("#threadLockBtn").classList.add("hidden");
  $("#threadTasksBtn")?.classList.add("hidden");
  $("#threadNoticesBtn").classList.add("hidden");
  $("#threadProvBadge").classList.add("hidden");
  $("#toggleSysBtn").classList.add("hidden");
  $("#threadSelectBtn")?.classList.add("hidden");
  exitMsgSelectMode();
  $("#threadConvertBtn").classList.add("hidden");
  $("#threadExportBtn").classList.add("hidden");
  $("#threadBackupsBtn").classList.add("hidden");
  $("#threadReloadBtn").classList.add("hidden");
  $("#inspectorToggleBtn")?.classList.add("hidden");
  syncInspectorDrawer();
  $("#topThreadSep").classList.add("hidden");
  $("#unlockerCard")?.classList.add("hidden");
  const titleEl = $("#threadTitle");
  titleEl.textContent = t("overview");
  titleEl.title = "";
  titleEl.classList.remove("is-thread");
  syncSidebarSelection();
  renderOverview();
  refreshStatusBadge();
}

let ctxTarget = null;

function openCtxMenu(x, y, prov, cid, rowEl) {
  closeCtxMenu();
  const conv = findConvByKey(prov, cid);
  ctxTarget = { provider: prov, cid, title: conv ? conv.title : cid, el: rowEl };
  rowEl?.classList.add("ctx-open");

  const menu = $("#ctxMenu");
  const pinBtn = $("#ctxPinBtn");
  if (pinBtn) {
    const pinned = isPinned(prov, cid);
    pinBtn.querySelector("span").textContent = t(pinned ? "unpin_chat" : "pin_chat");
  }
  const lockBtn = $("#ctxLockBtn");
  if (lockBtn) lockBtn.classList.toggle("hidden", prov !== "codex");
  $("#ctxNoticesBtn").classList.toggle("hidden", prov !== "claude");
  $("#ctxNoticesBtn").disabled = conv?.writable === false;
  const delBtn = $("#ctxDeleteBtn");
  disarmButton(delBtn);
  delBtn.disabled = false;
  delBtn.innerHTML = `${ico("trash")}<span class="arm-label">${esc(t("delete_conv"))}</span><span class="arm-bar"></span>`;

  menu.classList.remove("hidden");
  const mw = menu.offsetWidth || 216;
  const mh = menu.offsetHeight || 190;
  const px = Math.min(x, window.innerWidth - mw - 12);
  const py = Math.min(y, window.innerHeight - mh - 12);
  menu.style.left = Math.max(8, px) + "px";
  menu.style.top = Math.max(8, py) + "px";
}

function closeCtxMenu() {
  const menu = $("#ctxMenu");
  if (!menu.classList.contains("hidden")) {
    menu.classList.add("hidden");
    disarmButton($("#ctxDeleteBtn"));
  }
  ctxTarget?.el?.classList.remove("ctx-open");
  ctxTarget = null;
}

$("#convList").addEventListener("contextmenu", (ev) => {
  const item = ev.target.closest(".conv-item");
  if (!item) return;
  ev.preventDefault();
  openCtxMenu(ev.clientX, ev.clientY, item.dataset.prov, item.dataset.cid, item);
});

$("#ctxMenu").addEventListener("click", (ev) => {
  const btn = ev.target.closest("[data-ctx]");
  if (!btn || !ctxTarget) return;
  const action = btn.dataset.ctx;
  const { provider, cid, title, el } = ctxTarget;

  if (action === "open") {
    closeCtxMenu();
    openThread(provider, cid, { preserveSys: false });
  } else if (action === "pin") {
    closeCtxMenu();
    togglePin(provider, cid);
  } else if (action === "select") {
    closeCtxMenu();
    setMultiSelect(true);
    toggleSelectConv(provider, cid, false);
  } else if (action === "export") {
    closeCtxMenu();
    openExportModal(provider, cid, title);
  } else if (action === "convert") {
    closeCtxMenu();
    openConvertModal(provider, cid, title);
  } else if (action === "backups") {
    closeCtxMenu();
    openBackups(provider, cid);
  } else if (action === "copy-id") {
    closeCtxMenu();
    window.K1ttyDesktop.writeText(cid).then(() => toast(t("toast_id_copied"), "ok"));
  } else if (action === "lock-chat") {
    closeCtxMenu();
    if (!guardNotRunning(provider, cid)) return;
    openLockModal(provider, cid);
  } else if (action === "system-notices") {
    closeCtxMenu();
    openNoticeModal(provider, cid);
  } else if (action === "delete-conv") {
    ev.stopPropagation();
    if (!guardNotRunning(provider, cid)) { closeCtxMenu(); return; }
    handleArmedClick(btn, t("confirm_delete"), () => executeDeleteConv(provider, cid, el));
  }
});

document.addEventListener("click", (ev) => {
  if (!ev.target.closest("#ctxMenu") && !ev.target.closest("[data-more]")) {
    closeCtxMenu();
  }
});

function updateSidebarProviderCounts() {
  const counts = { all: STATE.allConvs.length };
  for (const pid of PROV_ORDER) counts[pid] = 0;
  for (let i = 0; i < STATE.allConvs.length; i++) {
    const p = STATE.allConvs[i].provider;
    counts[p] = (counts[p] || 0) + 1;
  }
  for (const [k, v] of Object.entries(counts)) {
    const el = $("#cnt-" + k);
    if (el) {
      const next = String(v);
      if (el.textContent !== next) el.textContent = next;
    }
  }
}

async function executeDeleteConv(provider, cid, rowEl) {
  closeCtxMenu();
  const targetRow = rowEl && rowEl.isConnected
    ? rowEl
    : (typeof CSS !== "undefined" && typeof CSS.escape === "function"
      ? $(`#convList .conv-item[data-prov="${CSS.escape(provider)}"][data-cid="${CSS.escape(cid)}"]`)
      : null);
  targetRow?.classList.add("is-deleting");
  try {
    const r = await rpc("delete_conv", provider, { cid, confirm: true });
    const job = await waitJob(r.job_id);
    const bdir = job.result?.backup;

    invalidateThreadCache(provider, cid);
    const convKey = `${provider}:${cid}`;
    const hadTreeRelation = STATE.allConvs.some((c) => c.provider === provider && (c.parent_id === cid || (c.id === cid && c.parent_id)));
    STATE.allConvs = STATE.allConvs.filter((c) => !(c.provider === provider && c.id === cid));
    pinnedSet.delete(convKey);
    selectedConvKeys.delete(convKey);
    sidebarRowElMap.delete(convKey);

    const reduced = document.documentElement?.dataset.motion === "reduced";
    if (targetRow && targetRow.isConnected && !reduced && typeof window !== "undefined" && typeof requestAnimationFrame === "function") {
      targetRow.classList.remove("is-deleting");
      targetRow.classList.add("removing");
      await new Promise((resolve) => setTimeout(resolve, 130));
    }

    const box = $("#convList");
    const canSurgicalRemove = !fullTextMode && !hadTreeRelation && targetRow && targetRow.isConnected && box && box.children.length > 1;
    if (canSurgicalRemove) {
      if (sidebarActiveRowEl === targetRow) sidebarActiveRowEl = null;
      targetRow.remove();
      const idx = sidebarRowKeys.indexOf(convKey);
      if (idx !== -1) {
        sidebarRowKeys.splice(idx, 1);
        sidebarRows.splice(idx, 1);
        if (idx < sidebarRendered) sidebarRendered = Math.max(0, sidebarRendered - 1);
      }
      box.__k1ttyHtml = null;
      box.__k1ttyFirst = box.firstElementChild;
      box.__k1ttySidebarFp = computeSidebarFingerprint(STATE.searchQuery.trim());
      updateSidebarProviderCounts();
      syncBatchBar();
      convListScrollbar?.update();
      maybeAppendSidebarRows();
    } else {
      renderSidebar();
    }

    if (STATE.active && STATE.active.provider === provider && STATE.active.id === cid) {
      showOverview();
    } else if (!STATE.active) {
      renderOverview();
    }
    rpc("backups_summary", "all", {}).then((bk) => {
      if (bk) {
        STATE.backupsSummary = bk;
        if (!STATE.active) renderOverview();
      }
    }).catch(() => {});

    toast(
      t("toast_conv_deleted"),
      "ok",
      bdir ? {
        label: t("toast_undo"),
        onClick: async () => {
          try {
            const rr = await rpc("restore", provider, { backup_dir: bdir, confirm: true });
            await waitJob(rr.job_id);
            toast(t("toast_conv_restored"), "ok");
            const pRefresh = refreshAll(true);
            await openThread(provider, cid, { preserveSys: false });
            pRefresh.catch(() => {});
          } catch (e) {
            toast(e.message, "err");
          }
        },
      } : null
    );
  } catch (e) {
    targetRow?.classList.remove("is-deleting", "removing");
    toast(e.message, "err");
  }
}

function toolIconFor(it) {
  if (it.subtype === "thinking" || it.tool === "thinking" || it.tool === "reasoning") return "layers";
  if (it.subtype === "tool_result") return "file-text";
  if (it.subtype === "tool_use" || (it.tool || "").toLowerCase() === "bash" || (it.tool || "").toLowerCase() === "shell") return "terminal";
  return "wrench";
}

function actionsBarHTML(it) {
  if (STATE.active && STATE.active.readonlyBackup) return "";
  const acts = it.actions || [];
  if (!acts.length) return "";
  const k = esc(it.key);
  const btns = [];
  if (acts.includes("edit")) {
    btns.push(`<button class="btn sm" data-act="edit" data-key="${k}">${ico("edit")}<span>${esc(t("edit"))}</span></button>`);
  }
  if (acts.includes("del_single")) {
    btns.push(`<button class="btn sm warn arm-btn" data-act="del-single" data-key="${k}">${ico("x")}<span class="arm-label">${esc(t("delete"))}</span><span class="arm-bar"></span></button>`);
  }
  if (acts.includes("cut_head")) {
    btns.push(`<button class="btn sm warn" data-act="cut-head" data-key="${k}">${ico("arrow-up")}<span>${esc(t("cut_above"))}</span></button>`);
  }
  if (acts.includes("cut_tail")) {
    btns.push(`<button class="btn sm danger" data-act="cut-tail" data-key="${k}">${ico("scissors")}<span>${esc(t("cut_below"))}</span></button>`);
  }
  return `<div class="msg-actions">${btns.join("")}</div>`;
}

const DISPLAY_TRUNC_LIMIT = 16000;
const MSG_PREVIEW_CHARS = 6000;
const TOOL_PREVIEW_CHARS = 8000;
const LARGE_PLAIN_LIMIT = 150000;

function isThinkingItem(it) {
  if (!it) return false;
  return String(it.subtype || "").toLowerCase() === "thinking"
    || String(it.tool || "").toLowerCase() === "thinking"
    || String(it.label || "").toLowerCase() === "reasoning";
}

function slicePlainPreview(text, maxChars) {
  const s = String(text || "");
  if (s.length <= maxChars) return s;
  let end = maxChars;
  const code = s.charCodeAt(end - 1);
  if (code >= 0xD800 && code <= 0xDBFF) end--;
  const nl = s.lastIndexOf("\n", end);
  if (nl > end - 240 && nl > maxChars * 0.7) end = nl;
  return s.slice(0, end);
}

function closeDanglingFence(text) {
  const lines = String(text || "").split("\n");
  let fenceChar = "";
  let fenceLen = 0;
  for (let i = 0; i < lines.length; i++) {
    const ln = lines[i];
    if (!fenceChar) {
      const m = ln.match(/^ {0,3}(`{3,}|~{3,})\s*[a-zA-Z0-9_+#.-]*\s*$/);
      if (m) {
        fenceChar = m[1][0];
        fenceLen = m[1].length;
      }
    } else {
      const m = ln.match(/^ {0,3}(`{3,}|~{3,})\s*$/);
      if (m && m[1][0] === fenceChar && m[1].length >= fenceLen) {
        fenceChar = "";
        fenceLen = 0;
      }
    }
  }
  return fenceChar ? `${text}\n${fenceChar.repeat(fenceLen)}` : text;
}

function sliceMarkdownPreview(text, maxChars) {
  return closeDanglingFence(slicePlainPreview(text, maxChars));
}

function expandBarHTML(fullBytes) {
  return `<div class="md-expand-bar"><span class="md-expand-note">${esc(t("truncated_notice"))}</span><button type="button" class="btn sm" data-act="expand-full">${ico("chev-down")}<span>${esc(t("expand_full_btn", { size: fmtSize(fullBytes) }))}</span></button></div>`;
}

function hydrateToolBlock(el, { highlight = true } = {}) {
  if (!el) return;
  const body = el.querySelector(".tool-body[data-lazy-tool]");
  if (!body) return;
  body.removeAttribute("data-lazy-tool");
  const it = el.__k1ttyItem;
  if (!it) return;
  const isThinking = isThinkingItem(it) || body.classList.contains("is-markdown");
  const rawText = el.__k1ttyFullText ?? it.text ?? "";
  const truncated = el.__k1ttyFullText == null && (it.text_truncated === true || rawText.length > DISPLAY_TRUNC_LIMIT);
  if (typeof removeBlockFindHighlights === "function") removeBlockFindHighlights(el);
  if (truncated) {
    const preview = isThinking
      ? sliceMarkdownPreview(rawText, TOOL_PREVIEW_CHARS)
      : slicePlainPreview(rawText, TOOL_PREVIEW_CHARS);
    const fullSize = Number(it.full_bytes) || rawText.length;
    body.dataset.truncated = "1";
    body.innerHTML = (isThinking ? fmtMarkdown(preview) : fmtToolText(preview)) + expandBarHTML(fullSize);
  } else if (rawText.length > LARGE_PLAIN_LIMIT) {
    body.innerHTML = `<pre class="md-large-plain">${esc(rawText)}</pre>`;
  } else {
    body.innerHTML = isThinking ? fmtMarkdown(rawText) : fmtToolText(rawText);
  }
  const details = body.parentElement;
  if (details && !details.querySelector(".msg-actions")) {
    const actsHtml = actionsBarHTML(it);
    if (actsHtml) details.insertAdjacentHTML("beforeend", actsHtml);
  }
  if (highlight && typeof applyThreadSearchHighlights === "function") {
    const findBar = $("#threadSearchBar");
    if (findBar && !findBar.classList.contains("hidden")) {
      applyThreadSearchHighlights($("#threadSearchInput")?.value || "", threadFindWholeWord, activeFindEl, block);
    }
  }
}

async function expandFullBlock(btn) {
  const block = btn?.closest(".msg-block, .notice-block, .tool-block");
  if (!block || !STATE.active) return;
  const it = block.__k1ttyItem;
  if (!it) return;
  const activeCtx = STATE.active;
  const isTool = block.classList.contains("tool-block");
  const body = block.querySelector(isTool ? ".tool-body" : ".msg-body");
  if (!body) return;
  const origHtml = btn.innerHTML;
  let fullText = block.__k1ttyFullText;
  if (fullText == null) {
    if (it.text_truncated) {
      btn.disabled = true;
      btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("loading_full_btn"))}</span>`;
      try {
        const payload = activeCtx.readonlyBackup
          ? { backup_dir: activeCtx.backupDir, cid: activeCtx.id, key: it.key }
          : { cid: activeCtx.id, key: it.key };
        const res = await rpc("entry_text", activeCtx.provider, payload);
        if (!block.isConnected || STATE.active !== activeCtx) return;
        fullText = typeof res === "string" ? res : (res?.text ?? it.text ?? "");
        block.__k1ttyFullText = fullText;
      } catch (e) {
        if (btn.isConnected) {
          btn.disabled = false;
          btn.innerHTML = origHtml;
        }
        toast(e?.message || String(e), "err");
        return;
      }
    } else {
      fullText = it.text || "";
      block.__k1ttyFullText = fullText;
    }
  }
  if (!block.isConnected || STATE.active !== activeCtx) return;
  if (fullText.length > 20000 && typeof requestAnimationFrame === "function") {
    btn.disabled = true;
    btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("loading_full_btn"))}</span>`;
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
    if (!block.isConnected || STATE.active !== activeCtx) return;
  }
  const isMarkdown = !isTool || body.classList.contains("is-markdown") || isThinkingItem(it);
  if (typeof removeBlockFindHighlights === "function") removeBlockFindHighlights(block);
  if (fullText.length > LARGE_PLAIN_LIMIT) {
    body.innerHTML = `<pre class="md-large-plain">${esc(fullText)}</pre>`;
  } else {
    body.innerHTML = isMarkdown ? fmtMarkdown(fullText) : fmtToolText(fullText);
  }
  body.removeAttribute("data-truncated");
  body.classList.remove("clamped");
  btn.closest(".md-expand-bar")?.remove();
  if (typeof applyThreadSearchHighlights === "function") {
    const findBar = $("#threadSearchBar");
    if (findBar && !findBar.classList.contains("hidden")) {
      applyThreadSearchHighlights($("#threadSearchInput")?.value || "", threadFindWholeWord, activeFindEl, block);
    }
  }
  feedScrollbar?.update();
}

function hydrateClampedBody(block, { expand = false } = {}) {
  if (!block) return false;
  let hydrated = false;
  const previewBody = block.querySelector(".msg-body[data-clamped-preview]");
  if (previewBody) {
    previewBody.removeAttribute("data-clamped-preview");
    const it = block.__k1ttyItem;
    const fullText = block.__k1ttyFullText ?? it?.text ?? "";
    if (fullText) {
      if (typeof removeBlockFindHighlights === "function") removeBlockFindHighlights(block);
      previewBody.innerHTML = fullText.length > LARGE_PLAIN_LIMIT
        ? `<pre class="md-large-plain">${esc(fullText)}</pre>`
        : fmtMarkdown(fullText);
    }
    hydrated = true;
  }
  if (expand) {
    const clampedBody = previewBody || block.querySelector(".msg-body.clamped");
    if (clampedBody) {
      clampedBody.classList.remove("clamped");
      const clampBtn = block.querySelector('[data-act="clamp"]');
      if (clampBtn) clampBtn.innerHTML = `${ico("chev-up")}<span>${esc(t("collapse"))}</span>`;
    }
  }
  return hydrated;
}

function renderItemHTML(it, provId) {
  const k = esc(it.key);
  const meta = PROV[provId] || { name: "AI" };

  if (it.kind === "user" || it.kind === "assistant") {
    const isUser = it.kind === "user";
    const who = isUser ? t("you") : meta.name;
    const chip = isUser ? ico("user") : aiImg(provId);
    const rawText = it.text || "";
    const truncated = it.text_truncated === true || rawText.length > DISPLAY_TRUNC_LIMIT;
    const clampLimit = isUser ? 900 : 2400;
    const long = !truncated && rawText.length > clampLimit;
    const clampedPreview = long && rawText.length > (isUser ? 1400 : 3000);
    const ghost = it.in_db === false;
    const bodyHtml = truncated
      ? fmtMarkdown(sliceMarkdownPreview(rawText, MSG_PREVIEW_CHARS))
      : clampedPreview
        ? fmtMarkdown(sliceMarkdownPreview(rawText, isUser ? 1300 : 2600))
        : fmtMarkdown(rawText);
    const fullSize = Number(it.full_bytes) || rawText.length;
    return `
      <article class="msg-block kind-${it.kind}${ghost ? " ghost" : ""}" data-key="${k}">
        <div class="msg-head">
          <span class="msg-sel-check" aria-hidden="true"></span>
          <span class="role-chip">${chip}</span>
          <span class="msg-who">${esc(who)}</span>
          ${!isUser && it.tool ? `<span class="mono-tag">${esc(it.tool)}</span>` : ""}
          ${it.ts ? `<span class="msg-time">${fmtTime(it.ts)}</span>` : ""}
          ${ghost ? `<span class="mono-tag warn">${esc(t("transcript_only"))}</span>` : ""}
        </div>
        <div class="msg-body${long ? " clamped" : ""}"${truncated ? ' data-truncated="1"' : ""}${clampedPreview ? ' data-clamped-preview="1"' : ""}>${bodyHtml}</div>
        ${long ? `<div class="clamp-bar"><button class="btn sm" data-act="clamp">${ico("chev-down")}<span>${esc(t("show_more"))}</span></button></div>` : ""}
        ${truncated ? expandBarHTML(fullSize) : ""}
        ${actionsBarHTML(it)}
      </article>`;
  }

  if (it.kind === "tool") {
    const iconName = toolIconFor(it);
    const isErr = String(it.status || "").toLowerCase() === "error";
    const name = localizeKind(it.label || it.tool || t("tool"));
    const isThinking = isThinkingItem(it);
    return `
      <div class="tool-block${isErr ? " is-error" : ""}" data-key="${k}">
        <details>
          <summary>
            <span class="msg-sel-check" aria-hidden="true"></span>
            ${ico("chev-right", "tool-chev")}
            ${ico(iconName, "tool-ico")}
            <span class="tool-name">${esc(name)}</span>
            ${isErr ? `<span class="mono-tag err">${esc(t("error"))}</span>` : ""}
            <span class="spacer"></span>
            ${it.ts ? `<span class="msg-time">${fmtTime(it.ts)}</span>` : ""}
          </summary>
          <div class="tool-body${isThinking ? " is-markdown" : ""}" data-lazy-tool="1"></div>
        </details>
      </div>`;
  }

  const isErr = it.kind === "error";
  const noticeType = provId === "claude" && ["info", "notice", "suggestion", "warning", "safety_classifier"].includes(it.notice_type) ? it.notice_type : "";
  const isGuard = noticeType === "safety_classifier" || (!noticeType && it.subtype === "safeguard");
  const iconName = isErr ? "alert" : (isGuard ? "shield" : noticeType === "warning" ? "warn" : "info");
  const rawText = it.text || "";
  const truncated = it.text_truncated === true || rawText.length > DISPLAY_TRUNC_LIMIT;
  const long = !truncated && rawText.length > 900;
  const clampedPreview = long && rawText.length > 1400;
  const bodyHtml = truncated
    ? fmtMarkdown(sliceMarkdownPreview(rawText, MSG_PREVIEW_CHARS))
    : clampedPreview
      ? fmtMarkdown(sliceMarkdownPreview(rawText, 1300))
      : fmtMarkdown(rawText);
  const fullSize = Number(it.full_bytes) || rawText.length;
  const noticeTitle = noticeType
    ? noticeType === "safety_classifier" ? t("notices_safety_label") : t("notices_" + noticeType)
    : isErr ? localizeUnlockerCategory(localizeKind(it.label || t("error"))) : localizeKind(it.label || t("system"));
  return `
    <article class="notice-block${isErr ? " is-error" : ""}${noticeType ? " notice-" + noticeType : ""}" data-key="${k}">
      <div class="msg-head">
        <span class="msg-sel-check" aria-hidden="true"></span>
        <span class="role-chip">${ico(iconName)}</span>
        <span class="msg-who">${esc(noticeTitle)}</span>
        ${it.code ? `<span class="mono-tag">${esc(it.code)}</span>` : ""}
        ${it.ts ? `<span class="msg-time">${fmtTime(it.ts)}</span>` : ""}
      </div>
      <div class="msg-body${long ? " clamped" : ""}"${truncated ? ' data-truncated="1"' : ""}${clampedPreview ? ' data-clamped-preview="1"' : ""}>${bodyHtml}</div>
      ${long ? `<div class="clamp-bar"><button class="btn sm" data-act="clamp">${ico("chev-down")}<span>${esc(t("show_more"))}</span></button></div>` : ""}
      ${truncated ? expandBarHTML(fullSize) : ""}
      ${actionsBarHTML(it)}
    </article>`;
}

function renderTurnsHTML(turns, provId) {
  const parts = [];
  for (const turn of turns) {
    for (const it of turn.items) parts.push(renderItemHTML(it, provId));
  }
  return parts.join("");
}

let activeStatusNote = "";

function syncTopThreadSep() {
  const sep = $("#topThreadSep");
  if (!sep) return;
  const ids = [
    "#threadFindBtn",
    "#toggleSysBtn",
    "#threadSelectBtn",
    "#inspectorToggleBtn",
  ];
  const anyVis = ids.some((sel) => {
    const el = $(sel);
    return el && !el.classList.contains("hidden");
  });
  sep.classList.toggle("hidden", !anyVis);
  syncInspectorSections();
}

const INSPECTOR_KEY = "k1tty_inspector_open";
let inspectorOpen = true;
try {
  const saved = localStorage.getItem(INSPECTOR_KEY);
  if (saved === "0") inspectorOpen = false;
  else if (saved === "1") inspectorOpen = true;
  else inspectorOpen = (typeof window !== "undefined" ? window.innerWidth >= 1200 : true);
} catch {}

function setInspectorOpen(next, persist = true) {
  inspectorOpen = !!next;
  if (persist) {
    try { localStorage.setItem(INSPECTOR_KEY, inspectorOpen ? "1" : "0"); } catch {}
  }
  syncInspectorDrawer();
}

function syncInspectorDrawer() {
  const drawer = $("#inspectorDrawer");
  const btn = $("#inspectorToggleBtn");
  const mainBody = drawer?.parentElement;
  const hasThread = !!STATE.active;
  const open = hasThread && inspectorOpen;
  mainBody?.classList.toggle("inspector-open", open);
  if (drawer) {
    drawer.classList.toggle("hidden", !hasThread);
    drawer.classList.toggle("is-collapsed", !open);
  }
  if (btn) {
    btn.classList.toggle("hidden", !hasThread);
    btn.classList.toggle("active-toggle", open);
    btn.setAttribute("aria-pressed", String(open));
  }
  syncInspectorSections();
}

function syncInspectorSections() {
  const stBtn = $("#threadStatusBtn");
  const stSec = $("#inspStatusSec");
  const stNote = $("#inspStatusNote");
  const stShow = !!stBtn && !stBtn.classList.contains("hidden");
  if (stSec) stSec.classList.toggle("hidden", !stShow);
  if (stNote) {
    stNote.textContent = stShow ? (activeStatusNote || "") : "";
    stNote.classList.toggle("hidden", !stShow || !activeStatusNote);
  }

  const tokPill = $("#threadTokenPill");
  const slimBtn = $("#threadSlimBtn");
  const ctxSec = $("#inspContextSec");
  const ctxShow = (!!tokPill && !tokPill.classList.contains("hidden")) || (!!slimBtn && !slimBtn.classList.contains("hidden"));
  if (ctxSec) ctxSec.classList.toggle("hidden", !ctxShow);

  const actIds = ["#threadTasksBtn", "#threadNoticesBtn", "#threadLockBtn", "#threadConvertBtn", "#threadExportBtn", "#threadBackupsBtn"];
  const actSec = $("#inspActionsSec");
  if (actSec) {
    const anyAct = actIds.some((sel) => {
      const el = $(sel);
      return el && !el.classList.contains("hidden");
    });
    actSec.classList.toggle("hidden", !anyAct);
  }

  const dot = $("#inspectorDot");
  if (dot) {
    dot.classList.remove("is-err", "is-warn", "is-ok");
    if (stShow && stBtn.classList.contains("err")) {
      dot.classList.remove("hidden");
      dot.classList.add("is-err");
    } else if (tokPill && !tokPill.classList.contains("hidden") && (tokPill.classList.contains("is-heavy") || tokPill.classList.contains("is-warn"))) {
      dot.classList.remove("hidden");
      dot.classList.add(tokPill.classList.contains("is-heavy") ? "is-err" : "is-warn");
    } else if (stShow && stBtn.classList.contains("running")) {
      dot.classList.remove("hidden");
      dot.classList.add("is-ok");
    } else {
      dot.classList.add("hidden");
    }
  }
}

function renderInspectorMeta(provider, cid, conv) {
  const sec = $("#inspMetaSec");
  const card = $("#inspMetaCard");
  if (!sec || !card) return;
  if (!provider || !cid) {
    sec.classList.add("hidden");
    card.innerHTML = "";
    return;
  }
  const meta = PROV[provider] || { name: provider };
  const rows = [
    `<div class="insp-meta-row"><span class="insp-meta-k">${esc(t("insp_meta_env"))}</span><span class="insp-meta-v">${esc(meta.name)}</span></div>`,
  ];
  if (conv?.size != null) {
    rows.push(`<div class="insp-meta-row"><span class="insp-meta-k">${esc(t("insp_meta_size"))}</span><span class="insp-meta-v">${esc(fmtSize(conv.size))}</span></div>`);
  }
  if (conv?.mtime) {
    rows.push(`<div class="insp-meta-row"><span class="insp-meta-k">${esc(t("insp_meta_updated"))}</span><span class="insp-meta-v">${esc(fmtShortMtime(conv.mtime))}</span></div>`);
  }
  if (conv?.badge) {
    rows.push(`<div class="insp-meta-row"><span class="insp-meta-k">${esc(t("insp_meta_project"))}</span><span class="insp-meta-v" title="${esc(conv.badge)}">${esc(localizeBadge(conv.badge))}</span></div>`);
  }
  rows.push(`<div class="insp-meta-row"><span class="insp-meta-k">${esc(t("insp_meta_id"))}</span><button type="button" class="insp-meta-id-btn" id="inspCopyIdBtn" data-copy-id="${esc(cid)}" title="${esc(cid)}"><span>${esc(cid)}</span>${ico("copy")}</button></div>`);
  card.innerHTML = rows.join("");
  sec.classList.remove("hidden");
}

$("#inspectorToggleBtn")?.addEventListener("click", () => setInspectorOpen(!inspectorOpen, true));
$("#inspectorCloseBtn")?.addEventListener("click", () => setInspectorOpen(false, true));
$("#inspMetaCard")?.addEventListener("click", (ev) => {
  const btn = ev.target.closest("#inspCopyIdBtn");
  if (!btn) return;
  const cid = btn.dataset.copyId;
  if (!cid) return;
  window.K1ttyDesktop?.writeText?.(cid)?.then(() => {
    toast(t("copied"), "ok");
  });
});

function statusTargetProvider() {
  if (STATE.active && STATE.active.readonlyBackup) return null;
  if (STATE.filterProv && STATE.filterProv !== "all") return STATE.filterProv;
  if (STATE.active) return STATE.active.provider;
  return null;
}

function isConvLocked(provId, cid = null) {
  if (STATE.active && !STATE.active.readonlyBackup && STATE.active.provider === provId) {
    if (!cid || STATE.active.id === cid) {
      if (STATE.active.fileLocked) return true;
      if (STATE.active.liveUnlocked) return false;
    }
  }
  const isAg = provId === "antigravity" || provId === "antigravity_cli";
  if (isAg && STATE.settings?.auto_restart_hub === true) return false;
  return !!STATE.providers[provId]?.blocked;
}

function guardNotRunning(provId, cid = null) {
  if (!isConvLocked(provId, cid)) return true;
  const pname = PROV[provId]?.name || STATE.providers[provId]?.name || provId;
  toast(t("toast_close_app_first", { name: pname }), "err");
  return false;
}

let dbUnlockActionPending = false;

function syncRunningGuard() {
  const wrap = $("#chatWrap");
  const banner = $("#runningGuardBanner");
  const txtEl = $("#runningGuardText");
  const iconEl = $("#runningGuardIcon");
  const actionsEl = $("#runningGuardActions");
  const unlockBtn = $("#runningUnlockDbBtn");
  const autoHubBtn = $("#runningAutoHubBtn");
  const autoHubLbl = $("#runningAutoHubLabel");
  const restartBtn = $("#runningRestartHubBtn");
  const relockBtn = $("#runningRelockDbBtn");
  if (!wrap || !banner || !txtEl) return;
  if (!STATE.active || STATE.active.readonlyBackup) {
    wrap.classList.remove("app-locked");
    banner.classList.add("hidden");
    banner.classList.remove("is-live-unlocked");
    if (actionsEl) actionsEl.classList.add("hidden");
    return;
  }
  const pid = STATE.active.provider;
  const locked = isConvLocked(pid, STATE.active.id);
  const isAg = pid === "antigravity" || pid === "antigravity_cli";
  const canUnlock = !!(STATE.active.canUnlockDb || isAg);
  const canRestart = !!(STATE.active.canRestartHub || isAg);
  const autoHubOn = isAg && STATE.settings?.auto_restart_hub === true;
  const provRunning = !!(STATE.providers[pid]?.running?.length);
  const liveUnlockedActive = !locked && !!STATE.active.liveUnlocked && !!STATE.active.presenceLocked;
  const autoHubActive = !locked && autoHubOn && (provRunning || !!STATE.active.presenceLocked);
  const pname = PROV[pid]?.name || pid;
  const busy = dbUnlockActionPending || autoRestartHubPending;

  wrap.classList.toggle("app-locked", locked);
  if (locked) {
    banner.classList.remove("hidden", "is-live-unlocked");
    if (iconEl) iconEl.innerHTML = '<use href="#i-lock"/>';
    txtEl.textContent = t(canUnlock ? "running_guard_unlock_banner" : "running_guard_banner", { name: pname });
    if (actionsEl) actionsEl.classList.toggle("hidden", !canUnlock && !canRestart);
    if (unlockBtn) {
      unlockBtn.classList.toggle("hidden", !canUnlock);
      unlockBtn.disabled = busy;
    }
    if (autoHubBtn) {
      autoHubBtn.classList.toggle("hidden", !isAg);
      autoHubBtn.disabled = busy;
      if (autoHubLbl) autoHubLbl.textContent = t(autoHubOn ? "auto_hub_off_btn" : "auto_hub_on_btn");
    }
    if (restartBtn) {
      restartBtn.classList.toggle("hidden", !canRestart);
      restartBtn.disabled = busy;
    }
    if (relockBtn) relockBtn.classList.add("hidden");
  } else if (autoHubActive) {
    banner.classList.remove("hidden");
    banner.classList.add("is-live-unlocked");
    if (iconEl) iconEl.innerHTML = '<use href="#i-refresh"/>';
    txtEl.textContent = t("auto_hub_banner", { name: pname });
    if (actionsEl) actionsEl.classList.remove("hidden");
    if (unlockBtn) unlockBtn.classList.add("hidden");
    if (autoHubBtn) {
      autoHubBtn.classList.remove("hidden");
      autoHubBtn.disabled = busy;
      if (autoHubLbl) autoHubLbl.textContent = t("auto_hub_off_btn");
    }
    if (restartBtn) {
      restartBtn.classList.toggle("hidden", !canRestart);
      restartBtn.disabled = busy;
    }
    if (relockBtn) relockBtn.classList.add("hidden");
  } else if (liveUnlockedActive) {
    banner.classList.remove("hidden");
    banner.classList.add("is-live-unlocked");
    if (iconEl) iconEl.innerHTML = '<use href="#i-unlock"/>';
    txtEl.textContent = t("live_unlocked_banner", { name: pname });
    if (actionsEl) actionsEl.classList.remove("hidden");
    if (unlockBtn) unlockBtn.classList.add("hidden");
    if (autoHubBtn) {
      autoHubBtn.classList.toggle("hidden", !isAg);
      autoHubBtn.disabled = busy;
      if (autoHubLbl) autoHubLbl.textContent = t(autoHubOn ? "auto_hub_off_btn" : "auto_hub_on_btn");
    }
    if (restartBtn) {
      restartBtn.classList.toggle("hidden", !canRestart);
      restartBtn.disabled = busy;
    }
    if (relockBtn) {
      relockBtn.classList.remove("hidden");
      relockBtn.disabled = busy;
    }
  } else {
    banner.classList.add("hidden");
    banner.classList.remove("is-live-unlocked");
    if (actionsEl) actionsEl.classList.add("hidden");
  }
  const lockBtn = $("#threadLockBtn");
  if (lockBtn) lockBtn.disabled = locked;
  updateThreadNoticesBtn();
  const codexUnlockBtn = $("#unlockerApplyBtn");
  if (codexUnlockBtn) codexUnlockBtn.disabled = locked;
}

function applyConvLockPayload(target, msg) {
  if (!target || !msg) return;
  if ("locked" in msg) target.fileLocked = !!msg.locked;
  if ("file_locked" in msg) target.fileLocked = !!msg.file_locked;
  if ("reason" in msg) target.lockReason = msg.reason || "";
  if ("lock_reason" in msg) target.lockReason = msg.lock_reason || "";
  if ("live_unlocked" in msg) target.liveUnlocked = !!msg.live_unlocked;
  if ("presence_locked" in msg) target.presenceLocked = !!msg.presence_locked;
  if ("can_unlock_db" in msg) target.canUnlockDb = !!msg.can_unlock_db;
  if ("can_restart_hub" in msg) target.canRestartHub = !!msg.can_restart_hub;
}

function onConvLockUpdate(msg) {
  if (!STATE.active || STATE.active.readonlyBackup) return;
  if (STATE.active.provider !== msg.provider || STATE.active.id !== msg.cid) return;
  const prev = `${STATE.active.fileLocked}|${STATE.active.liveUnlocked}|${STATE.active.presenceLocked}|${STATE.active.lockReason}`;
  applyConvLockPayload(STATE.active, msg);
  const next = `${STATE.active.fileLocked}|${STATE.active.liveUnlocked}|${STATE.active.presenceLocked}|${STATE.active.lockReason}`;
  if (prev !== next) refreshStatusBadge();
}

async function runLiveUnlockOp(op) {
  if (dbUnlockActionPending || !STATE.active || STATE.active.readonlyBackup) return;
  const { provider, id } = STATE.active;
  const pname = PROV[provider]?.name || provider;
  dbUnlockActionPending = true;
  syncRunningGuard();
  try {
    const res = await rpc(op, provider, { cid: id });
    if (STATE.active && STATE.active.provider === provider && STATE.active.id === id) {
      applyConvLockPayload(STATE.active, res);
    }
    refreshStatusBadge();
    if (op === "unlock_db") {
      toast(t("toast_db_unlocked"), "ok");
    } else if (op === "relock_db") {
      toast(t("toast_db_relocked"), "ok");
    } else if (op === "restart_hub") {
      const pids = Array.isArray(res.pids) ? res.pids : [];
      if (pids.length) {
        toast(t("toast_hub_restarted", { name: pname, pids: pids.join(", ") }), "ok");
      } else {
        toast(t("toast_hub_not_found", { name: pname }));
      }
      if (STATE.active && STATE.active.provider === provider && STATE.active.id === id) {
        refreshCurrentTranscript({ force: true }).catch(() => {});
      }
    }
  } catch (err) {
    toast(err?.message || String(err), "err");
  } finally {
    dbUnlockActionPending = false;
    syncRunningGuard();
  }
}

$("#runningUnlockDbBtn")?.addEventListener("click", () => runLiveUnlockOp("unlock_db"));
$("#runningAutoHubBtn")?.addEventListener("click", () => setAutoRestartHub(STATE.settings?.auto_restart_hub !== true));
$("#runningRelockDbBtn")?.addEventListener("click", () => runLiveUnlockOp("relock_db"));
$("#runningRestartHubBtn")?.addEventListener("click", () => runLiveUnlockOp("restart_hub"));

function refreshStatusBadge() {
  const pid = statusTargetProvider();
  if (!pid) {
    const btn = $("#threadStatusBtn");
    if (btn) btn.classList.add("hidden");
    activeStatusNote = "";
    syncTopThreadSep();
    syncRunningGuard();
    return;
  }
  const writable = (STATE.active && STATE.active.provider === pid)
    ? STATE.active.writable
    : (STATE.providers[pid]?.writable !== false);
  updateThreadStatus(pid, writable);
  syncRunningGuard();
}

let procsFlushTimer = 0;
let procsFlushRaf = 0;

function flushProcsUi() {
  procsFlushTimer = 0;
  if (feedIsScrolling || msgSelectBusy) {
    procsFlushTimer = setTimeout(flushProcsUi, 200);
    return;
  }
  const run = () => {
    procsFlushRaf = 0;
    if (feedIsScrolling || msgSelectBusy) {
      procsFlushTimer = setTimeout(flushProcsUi, 200);
      return;
    }
    refreshStatusBadge();
    if (!STATE.active) renderOverview();
  };
  if (typeof requestAnimationFrame === "function") {
    if (!procsFlushRaf) procsFlushRaf = requestAnimationFrame(run);
  } else {
    run();
  }
}

function onProcsUpdate(delta) {
  if (!delta || typeof delta !== "object") return;
  let changed = false;
  for (const [pid, st] of Object.entries(delta)) {
    if (!st || typeof st !== "object") continue;
    const prev = STATE.providers[pid];
    const prevRun = Array.isArray(prev?.running) ? prev.running.join(",") : "";
    const nextRun = Array.isArray(st.running) ? st.running.join(",") : "";
    if (!prev || prev.blocked !== st.blocked || prev.available !== st.available || prev.writable !== st.writable || prevRun !== nextRun) {
      changed = true;
    }
    STATE.providers[pid] = st;
  }
  if (!changed) return;
  if (procsFlushTimer) clearTimeout(procsFlushTimer);
  procsFlushTimer = setTimeout(flushProcsUi, feedIsScrolling ? 260 : 120);
}

function updateThreadStatus(provId, writable) {
  const btn = $("#threadStatusBtn");
  const st = STATE.providers[provId];
  if (!st) {
    btn.classList.add("hidden");
    activeStatusNote = "";
    syncTopThreadSep();
    return;
  }

  let show = false, cls = "", iconName = "app-window", pillTxt = "", msg = "";
  const pname = PROV[provId]?.name || st.name || provId;
  const activeFileLocked = !!(STATE.active && !STATE.active.readonlyBackup && STATE.active.provider === provId && STATE.active.fileLocked);
  const isAg = provId === "antigravity" || provId === "antigravity_cli";
  const activeAutoHub = !!(isAg && STATE.active && !STATE.active.readonlyBackup && STATE.active.provider === provId && !activeFileLocked && STATE.settings?.auto_restart_hub === true && ((st.running && st.running.length) || STATE.active.presenceLocked));
  const activeLiveUnlocked = !!(STATE.active && !STATE.active.readonlyBackup && STATE.active.provider === provId && !activeFileLocked && STATE.active.liveUnlocked && STATE.active.presenceLocked);
  if (activeFileLocked || (st.blocked && !activeLiveUnlocked && !activeAutoHub)) {
    show = true;
    cls = "err";
    iconName = "lock";
    pillTxt = t("pill_blocked", { name: pname });
    msg = t("toast_close_app_first", { name: pname });
  } else if (activeAutoHub) {
    show = true;
    cls = "running";
    iconName = "refresh";
    pillTxt = t("pill_auto_hub");
    msg = t("auto_hub_banner", { name: pname });
  } else if (activeLiveUnlocked) {
    show = true;
    cls = "running";
    iconName = "unlock";
    pillTxt = t("pill_live_unlocked");
    msg = t("live_unlocked_banner", { name: pname });
  } else if (st.available && st.running && st.running.length) {
    show = true;
    cls = "running";
    iconName = "app-window";
    pillTxt = t("pill_running", { name: pname });
    msg = localizeProviderNote(st);
  } else if (!writable && STATE.active && STATE.active.provider === provId) {
    show = true;
    cls = "ro";
    iconName = "eye";
    pillTxt = t("status_ro");
    msg = t("status_ro");
  }
  if (show && msg && !msg.toLowerCase().includes(pname.toLowerCase())) {
    msg = `${pname} · ${msg}`;
  }
  activeStatusNote = msg;
  btn.className = "insp-status-btn status-pill " + cls + (show ? "" : " hidden");
  btn.title = msg;
  btn.setAttribute("aria-label", msg || pillTxt || pname);
  btn.innerHTML = `${ico(iconName)}<span class="status-pill-txt">${esc(pillTxt)}</span>`;
  syncTopThreadSep();
}
$("#threadStatusBtn").onclick = () => {
  if (activeStatusNote) toast(activeStatusNote);
};

let subagentDrawerOpen = false;

function renderSubagentBanner(conv) {
  const banner = $("#subagentBanner");
  if (!banner) return;
  if (!conv) {
    subagentDrawerOpen = false;
    banner.classList.add("hidden");
    banner.innerHTML = "";
    return;
  }
  const rawChildren = getConvChildren(conv.provider, conv.id);
  const children = rawChildren.length > 1
    ? rawChildren.slice().sort((a, b) => (b.__k1ttyMtimeTs ?? (Number(b.mtime_ts) || 0)) - (a.__k1ttyMtimeTs ?? (Number(a.mtime_ts) || 0)))
    : rawChildren;

  if (conv.is_subagent || conv.parent_id) {
    const parentId = conv.parent_id || "";
    const parentConv = parentId ? findConvByKey(conv.provider, parentId) : null;
    const parentTitle = parentConv?.title || conv.parent_title || parentId;
    const badgeLabel = conv.is_subagent ? t("subagent_tag") : t("subagent_child_tag");
    const typePill = conv.agent_type
      ? `<span class="subagent-banner-type">${esc(conv.agent_type)}</span>`
      : "";
    const openBtn = parentConv
      ? `<button type="button" class="btn sm" data-open-thread-prov="${esc(conv.provider)}" data-open-thread-cid="${esc(parentId)}">${ico("external")}<span>${esc(t("subagent_open_parent"))}</span></button>`
      : "";
    const kidsToggle = children.length
      ? `<button type="button" class="btn sm" data-toggle-sublist="1" aria-expanded="${subagentDrawerOpen ? "true" : "false"}">${ico(subagentDrawerOpen ? "chev-up" : "chev-down")}<span>${esc(t("subagent_list_label", { n: children.length }))}</span></button>`
      : "";
    const kidsList = children.length && subagentDrawerOpen ? renderSubagentDrawerList(children) : "";
    banner.innerHTML = `
      <div class="subagent-banner-row">
        ${ico("git-branch")}
        <span class="subagent-banner-badge">${esc(badgeLabel)}</span>
        ${typePill}
        <span class="subagent-banner-muted">${esc(t("subagent_linked_to"))}</span>
        <span class="subagent-parent-name" title="${esc(parentTitle)}">${esc(parentTitle)}</span>
        <span class="spacer"></span>
        ${kidsToggle}
        ${openBtn}
      </div>
      ${kidsList}
    `;
    banner.classList.remove("hidden");
    return;
  }
  if (!children.length) {
    subagentDrawerOpen = false;
    banner.classList.add("hidden");
    banner.innerHTML = "";
    return;
  }
  const kidsList = subagentDrawerOpen ? renderSubagentDrawerList(children) : "";
  banner.innerHTML = `
    <div class="subagent-banner-row">
      ${ico("git-branch")}
      <span class="subagent-banner-muted">${esc(t("subagent_list_label", { n: children.length }))}</span>
      <span class="spacer"></span>
      <button type="button" class="btn sm" data-toggle-sublist="1" aria-expanded="${subagentDrawerOpen ? "true" : "false"}">
        ${ico(subagentDrawerOpen ? "chev-up" : "chev-down")}
        <span>${esc(t(subagentDrawerOpen ? "subagent_hide_list" : "subagent_show_list"))}</span>
      </button>
    </div>
    ${kidsList}
  `;
  banner.classList.remove("hidden");
}

function renderSubagentDrawerList(children) {
  const rows = children.map((ch) => {
    const tag = ch.is_subagent
      ? `<span class="conv-agent-tag">${esc(t("subagent_tag"))}</span>`
      : "";
    return `<button type="button" class="subagent-list-row" data-open-thread-prov="${esc(ch.provider)}" data-open-thread-cid="${esc(ch.id)}" title="${esc(ch.title)}">
      ${ico("git-branch")}
      <span class="subagent-list-title">${esc(ch.title)}</span>
      ${tag}
      <span class="subagent-list-meta">${fmtSize(ch.size)} · ${esc(fmtShortMtime(ch.mtime))}</span>
    </button>`;
  }).join("");
  return `<div class="subagent-list">${rows}</div>`;
}

$("#subagentBanner")?.addEventListener("click", (ev) => {
  if (ev.target.closest("[data-toggle-sublist]")) {
    subagentDrawerOpen = !subagentDrawerOpen;
    const activeConv = STATE.active
      ? findConvByKey(STATE.active.provider, STATE.active.id)
      : null;
    renderSubagentBanner(activeConv || null);
    return;
  }
  const btn = ev.target.closest("[data-open-thread-cid]");
  if (!btn) return;
  subagentDrawerOpen = false;
  openThread(btn.dataset.openThreadProv, btn.dataset.openThreadCid, { preserveSys: false });
});

 
 
 
let threadTransitionTimer = null;
const THREAD_CACHE = new Map();
const THREAD_CACHE_MAX = 8;
const THREAD_CACHE_MAX_CHARS = 4000000;
const THREAD_CACHE_ITEM_MAX_CHARS = 1800000;
const threadCacheSizes = new Map();
let threadCacheChars = 0;
function estimateTranscriptChars(response) {
  let total = 0;
  const turns = response?.turns;
  if (!Array.isArray(turns)) return 0;
  for (let i = 0; i < turns.length; i++) {
    const items = turns[i]?.items;
    if (!Array.isArray(items)) continue;
    for (let j = 0; j < items.length; j++) {
      total += (items[j]?.text || "").length + 64;
    }
  }
  return total;
}
function threadCacheKey(provider, cid, showSys) {
  return `${provider}\x1f${cid}\x1f${showSys ? 1 : 0}`;
}
function getThreadCache(provider, cid, showSys) {
  const key = threadCacheKey(provider, cid, showSys);
  const hit = THREAD_CACHE.get(key);
  if (!hit) return null;
  THREAD_CACHE.delete(key);
  THREAD_CACHE.set(key, hit);
  return hit;
}
function setThreadCache(provider, cid, showSys, response) {
  if (!provider || !cid || !response || response.has_newer) return;
  const key = threadCacheKey(provider, cid, showSys);
  const prevSize = threadCacheSizes.get(key);
  if (prevSize !== undefined) {
    threadCacheChars -= prevSize;
    threadCacheSizes.delete(key);
    THREAD_CACHE.delete(key);
  }
  const size = estimateTranscriptChars(response);
  if (size > THREAD_CACHE_ITEM_MAX_CHARS) return;
  while (THREAD_CACHE.size >= THREAD_CACHE_MAX || (threadCacheChars + size > THREAD_CACHE_MAX_CHARS && THREAD_CACHE.size > 0)) {
    const oldestKey = THREAD_CACHE.keys().next().value;
    const oldestSize = threadCacheSizes.get(oldestKey) || 0;
    threadCacheChars -= oldestSize;
    threadCacheSizes.delete(oldestKey);
    THREAD_CACHE.delete(oldestKey);
  }
  THREAD_CACHE.set(key, response);
  threadCacheSizes.set(key, size);
  threadCacheChars += size;
}
function invalidateThreadCache(provider = null, cid = null) {
  if (!provider) {
    THREAD_CACHE.clear();
    threadCacheSizes.clear();
    threadCacheChars = 0;
    return;
  }
  if (!cid) {
    const prefix = `${provider}\x1f`;
    for (const k of Array.from(THREAD_CACHE.keys())) {
      if (k.startsWith(prefix)) {
        threadCacheChars -= threadCacheSizes.get(k) || 0;
        threadCacheSizes.delete(k);
        THREAD_CACHE.delete(k);
      }
    }
    return;
  }
  for (const flag of [false, true]) {
    const k = threadCacheKey(provider, cid, flag);
    if (THREAD_CACHE.has(k)) {
      threadCacheChars -= threadCacheSizes.get(k) || 0;
      threadCacheSizes.delete(k);
      THREAD_CACHE.delete(k);
    }
  }
}
function sameTranscriptResponse(a, b) {
  if (a === b) return true;
  if (!a || !b) return false;
  if (!!a.has_more !== !!b.has_more || !!a.has_newer !== !!b.has_newer) return false;
  if (a.cursor !== b.cursor || a.page_msgs !== b.page_msgs) return false;
  if ((a.writable !== false) !== (b.writable !== false) || !!a.file_locked !== !!b.file_locked) return false;
  if (!!a.blocked_info?.is_blocked !== !!b.blocked_info?.is_blocked) return false;
  const ia = transcriptItems(a.turns);
  const ib = transcriptItems(b.turns);
  if (ia.length !== ib.length) return false;
  for (let i = 0; i < ia.length; i++) {
    if (!sameTranscriptItem(ia[i], ib[i])) return false;
  }
  return true;
}
let bottomSettleToken = 0;
let bottomSettleRaf1 = 0;
let bottomSettleRaf2 = 0;
let bottomSettleTimer = 0;
let bottomSettleScrollEl = null;
function bottomSettleActive() {
  return !!(bottomSettleRaf1 || bottomSettleRaf2 || bottomSettleTimer);
}
function cancelBottomSettle() {
  bottomSettleToken++;
  if (bottomSettleRaf1 && typeof cancelAnimationFrame === "function") cancelAnimationFrame(bottomSettleRaf1);
  if (bottomSettleRaf2 && typeof cancelAnimationFrame === "function") cancelAnimationFrame(bottomSettleRaf2);
  if (bottomSettleTimer) clearTimeout(bottomSettleTimer);
  bottomSettleRaf1 = 0;
  bottomSettleRaf2 = 0;
  bottomSettleTimer = 0;
  if (bottomSettleScrollEl?.style && !STATE.active?.loading) {
    bottomSettleScrollEl.style.overflowAnchor = "";
  }
  bottomSettleScrollEl = null;
}
function scrollFeedToBottom(token = null, context = null) {
  cancelBottomSettle();
  const scroll = $("#feedScroll");
  const feed = $("#chatFeed");
  if (!scroll) return;
  contextLoadingGuard = true;
  if (scroll.style) scroll.style.overflowAnchor = "none";
  bottomSettleScrollEl = scroll;
  const pinNow = (useIntoView) => {
    if (useIntoView) {
      const last = feed?.lastElementChild || feed?.children?.[feed.children.length - 1];
      if (typeof last?.scrollIntoView === "function") {
        last.scrollIntoView({ block: "end", behavior: "instant" });
      }
    }
    scroll.scrollTop = scroll.scrollHeight;
  };
  pinNow(true);
  if (typeof requestAnimationFrame !== "function") {
    if (scroll.style && !STATE.active?.loading) scroll.style.overflowAnchor = "";
    bottomSettleScrollEl = null;
    releaseContextLoadingGuard();
    return;
  }
  const settleId = bottomSettleToken;
  const stillValid = () => settleId === bottomSettleToken
    && (token == null || token === STATE.loadingThreadToken)
    && (context == null || context === STATE.active);
  const finishSettle = () => {
    if (scroll.style && !STATE.active?.loading) scroll.style.overflowAnchor = "";
    if (typeof updateScrollBtn === "function") updateScrollBtn();
    if (typeof feedScrollbar !== "undefined") feedScrollbar?.update();
    releaseContextLoadingGuard();
    bottomSettleTimer = setTimeout(() => {
      bottomSettleTimer = 0;
      if (!stillValid()) return;
      if (scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 2) {
        pinNow(false);
        if (typeof updateScrollBtn === "function") updateScrollBtn();
        if (typeof feedScrollbar !== "undefined") feedScrollbar?.update();
      }
      bottomSettleScrollEl = null;
    }, 160);
  };
  bottomSettleRaf1 = requestAnimationFrame(() => {
    bottomSettleRaf1 = 0;
    if (!stillValid()) return;
    if (scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 2) {
      pinNow(true);
      bottomSettleRaf2 = requestAnimationFrame(() => {
        bottomSettleRaf2 = 0;
        if (!stillValid()) return;
        if (scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight > 2) pinNow(false);
        finishSettle();
      });
      return;
    }
    finishSettle();
  });
}
let contextLoadingGuard = false;
let contextLoadingGuardTimer = 0;
function releaseContextLoadingGuard() {
  if (contextLoadingGuardTimer) {
    clearTimeout(contextLoadingGuardTimer);
    contextLoadingGuardTimer = 0;
  }
  if (typeof window === "undefined") {
    contextLoadingGuard = false;
    return;
  }
  contextLoadingGuardTimer = setTimeout(() => {
    contextLoadingGuardTimer = 0;
    contextLoadingGuard = false;
  }, 120);
}
const feedRowMap = new Map();
let transcriptRenderSequence = 0;
let transcriptEntryAnimation = null;
const transcriptMutations = new Set();
function transcriptMutationKey(provider, cid) {
  return JSON.stringify([provider, cid]);
}
function transcriptMutationPending(context = STATE.active) {
  return !!context && transcriptMutations.has(transcriptMutationKey(context.provider, context.cid ?? context.id));
}
function canMutateTranscript(context = STATE.active) {
  return !!context?.hasRendered && !context.readonlyBackup && !context.loading
    && !context.needsRefresh && !transcriptMutationPending(context);
}
function beginTranscriptMutation(context) {
  if (transcriptMutationPending(context)) return false;
  invalidateThreadCache(context.provider, context.cid);
  if (STATE.active?.provider === context.provider && STATE.active.id === context.cid) {
    if (!canMutateTranscript()) return false;
     
    STATE.loadingThreadToken++;
    STATE.active.transcriptCache?.clear();
  }
  transcriptMutations.add(transcriptMutationKey(context.provider, context.cid));
  return true;
}
async function finishTranscriptMutation(context, changed) {
  transcriptMutations.delete(transcriptMutationKey(context.provider, context.cid));
  if (changed) await refreshAfterTranscriptMutation(context);
}
function resetThreadTransition() {
  if (threadTransitionTimer !== null) {
    clearTimeout(threadTransitionTimer);
    threadTransitionTimer = null;
  }
  const overlay = $("#threadTransitionOverlay");
  overlay?.classList.remove("is-visible");
  overlay?.setAttribute("aria-hidden", "true");
  const wrap = $("#chatWrap");
  wrap?.removeAttribute("aria-busy");
  wrap?.removeAttribute("data-loading-kind");
  const scroll = $("#feedScroll");
  if (scroll) {
    scroll.inert = false;
    if (scroll.style && !bottomSettleActive()) scroll.style.overflowAnchor = "";
  }
  if (STATE.active) STATE.active.loading = false;
  $("#toggleSysBtn")?.removeAttribute("aria-busy");
  updateThreadNoticesBtn();
  releaseContextLoadingGuard();
}
function beginThreadTransition(token, { update = false } = {}) {
  transcriptEntryAnimation?.cancel();
  transcriptEntryAnimation = null;
  if (threadTransitionTimer !== null) clearTimeout(threadTransitionTimer);
  if (contextLoadingGuardTimer) {
    clearTimeout(contextLoadingGuardTimer);
    contextLoadingGuardTimer = 0;
  }
  contextLoadingGuard = true;
  const wrap = $("#chatWrap");
  wrap?.setAttribute("aria-busy", "true");
  wrap?.setAttribute("data-loading-kind", update ? "update" : "open");
  const scroll = $("#feedScroll");
  if (scroll) {
    scroll.inert = !update;
    scroll.style.overflowAnchor = "none";
  }
  if (STATE.active) STATE.active.loading = true;
  const overlay = $("#threadTransitionOverlay");
   
  threadTransitionTimer = setTimeout(() => {
    threadTransitionTimer = null;
    if (token !== STATE.loadingThreadToken) return;
    overlay?.classList.add("is-visible");
    overlay?.setAttribute("aria-hidden", "false");
  }, 130);
}
function finishThreadTransition(token) {
  if (token === STATE.loadingThreadToken) resetThreadTransition();
}

function transcriptItems(turns) {
  return (turns || []).flatMap((turn) => turn.items || []);
}

function hashTranscriptText(str) {
  let h1 = 0x811c9dc5;
  let h2 = 0x9e3779b9;
  const len = str.length;
  for (let i = 0; i < len; i++) {
    const c = str.charCodeAt(i);
    h1 ^= c;
    h1 = Math.imul(h1, 0x01000193);
    h2 ^= (c + i) & 0xffff;
    h2 = Math.imul(h2, 0x85ebca6b);
  }
  return `${len}:${(h1 >>> 0).toString(36)}:${(h2 >>> 0).toString(36)}`;
}

function transcriptIdentity(item) {
  const text = item.text || "";
  return `${item.kind || ""}\x1f${item.ts || ""}\x1f${item.tool || ""}\x1f${hashTranscriptText(text)}`;
}

function getRowIdentity(row) {
  if (!row) return "";
  if (row.__k1ttyIdentity !== undefined) return row.__k1ttyIdentity;
  const item = row.__k1ttyItem;
  row.__k1ttyIdentity = item ? transcriptIdentity(item) : "";
  return row.__k1ttyIdentity;
}

function sameTranscriptItem(previous, next) {
  if (!previous) return false;
  for (const key of ["key", "kind", "text", "tool", "label", "subtype", "notice_type", "level", "status", "code", "ts", "in_db", "text_truncated", "full_bytes"]) {
    if (previous[key] !== next[key]) return false;
  }
  const a = previous.actions || [], b = next.actions || [];
  return a.length === b.length && a.every((action, index) => action === b[index]);
}

function transcriptClock() {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function yieldTranscriptWork() {
   
   
  if (typeof scheduler !== "undefined" && scheduler.yield) return scheduler.yield();
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function animateTranscriptEntry() {
  transcriptEntryAnimation?.cancel();
  transcriptEntryAnimation = null;
  if (document.documentElement?.dataset.motion === "reduced") return;
  const target = $(".feed-inner") || $("#feedScroll");
  if (typeof target?.animate !== "function") return;
  const animation = target.animate([
    { opacity: 0.01, transform: "translateY(7px)" },
    { opacity: 1, transform: "translateY(0)" },
  ], { duration: 210, easing: "cubic-bezier(0.22, 1, 0.36, 1)" });
  transcriptEntryAnimation = animation;
   
   
  animation.finished?.catch(() => {});
  animation.onfinish = () => { if (transcriptEntryAnimation === animation) transcriptEntryAnimation = null; };
}

if (typeof window !== "undefined") window.addEventListener("k1tty:appearancechange", (event) => {
  if (event.detail?.reducedMotion) {
    transcriptEntryAnimation?.cancel();
    transcriptEntryAnimation = null;
  }
});

function captureTranscriptAnchor() {
  const scroll = $("#feedScroll");
  const top = scroll.getBoundingClientRect().top;
  const maxScroll = Math.max(0, scroll.scrollHeight - scroll.clientHeight);
  const ratio = maxScroll > 0 ? Math.min(1, Math.max(0, scroll.scrollTop / maxScroll)) : 0;
  const rows = Array.from($("#chatFeed").children).filter((el) => el.dataset.key);
  const measured = new Map();
  const position = (index) => {
    if (measured.has(index)) return measured.get(index);
    const el = rows[index];
    const rect = el.getBoundingClientRect();
    const result = {
      key: el.dataset.key,
      identity: getRowIdentity(el),
      offset: rect.top - top,
      bottom: rect.bottom - top,
      index,
      message: el.matches(".kind-user, .kind-assistant"),
    };
    measured.set(index, result);
    return result;
  };
  let low = 0, high = rows.length;
  while (low < high) {
    const middle = (low + high) >>> 1;
    if (position(middle).bottom <= 0) low = middle + 1;
    else high = middle;
  }
  const visible = [];
  for (let index = low; index < rows.length; index++) {
    const row = position(index);
    if (row.offset >= scroll.clientHeight) break;
    visible.push(row);
    if (row.message && row.offset >= 0) break;
  }
  const first = visible.find((row) => row.message && row.offset >= 0)
    || visible.find((row) => row.message) || visible[0];
  if (!first) return { top: scroll.scrollTop, maxScroll, ratio, candidates: [] };
  const candidates = [first];
  const seenIndices = new Set([first.index]);
  for (let distance = 1; candidates.length < 13 && distance < rows.length; distance++) {
    if (first.index - distance >= 0) {
      candidates.push(position(first.index - distance));
      seenIndices.add(first.index - distance);
    }
    if (candidates.length < 13 && first.index + distance < rows.length) {
      candidates.push(position(first.index + distance));
      seenIndices.add(first.index + distance);
    }
  }
  if (!first.message) {
    for (let j = first.index - 1; j >= 0; j--) {
      if (rows[j].matches(".kind-user, .kind-assistant, .notice-block")) {
        if (!seenIndices.has(j)) candidates.push(position(j));
        break;
      }
    }
    for (let j = first.index + 1; j < rows.length; j++) {
      if (rows[j].matches(".kind-user, .kind-assistant, .notice-block")) {
        if (!seenIndices.has(j)) candidates.push(position(j));
        break;
      }
    }
  }
  return { top: scroll.scrollTop, maxScroll, ratio, candidates };
}

function restoreTranscriptAnchor(anchor, { settle = false, token = null, context = null } = {}) {
  if (!anchor) return;
  const scroll = $("#feedScroll");
  const top = scroll.getBoundingClientRect().top;
  const rows = Array.from($("#chatFeed").children);
  const byKey = new Map(rows.map((row) => [row.dataset.key, row]));
  let byIdentity = null;
  const getByIdentity = () => {
    if (byIdentity) return byIdentity;
    byIdentity = new Map();
    for (const row of rows) {
      const id = getRowIdentity(row);
      if (id && !byIdentity.has(id)) byIdentity.set(id, row);
    }
    return byIdentity;
  };
  for (const candidate of anchor.candidates) {
    const keyed = byKey.get(candidate.key);
    const el = keyed && getRowIdentity(keyed) === candidate.identity ? keyed : getByIdentity().get(candidate.identity);
    if (!el) continue;
    const alignEl = () => {
      if (el.isConnected === false) return;
      const curTop = scroll.getBoundingClientRect().top;
      const delta = el.getBoundingClientRect().top - curTop - candidate.offset;
      if (Math.abs(delta) > 0.5) scroll.scrollTop += delta;
    };
    alignEl();
    if (settle && typeof requestAnimationFrame === "function") {
      cancelBottomSettle();
      if (scroll.style) scroll.style.overflowAnchor = "none";
      bottomSettleScrollEl = scroll;
      const settleId = bottomSettleToken;
      const stillValid = () => settleId === bottomSettleToken
        && (token == null || token === STATE.loadingThreadToken)
        && (context == null || context === STATE.active)
        && el.isConnected !== false;
      bottomSettleRaf1 = requestAnimationFrame(() => {
        bottomSettleRaf1 = 0;
        if (!stillValid()) return;
        alignEl();
        bottomSettleRaf2 = requestAnimationFrame(() => {
          bottomSettleRaf2 = 0;
          if (!stillValid()) return;
          alignEl();
          if (scroll.style && !STATE.active?.loading) scroll.style.overflowAnchor = "";
          bottomSettleScrollEl = null;
          if (typeof updateScrollBtn === "function") updateScrollBtn();
          if (typeof feedScrollbar !== "undefined") feedScrollbar?.update();
        });
      });
    }
    return;
  }
  if (typeof anchor.ratio === "number" && anchor.maxScroll > 0) {
    const newMax = Math.max(0, scroll.scrollHeight - scroll.clientHeight);
    scroll.scrollTop = Math.round(anchor.ratio * newMax);
  } else {
    scroll.scrollTop = anchor.top;
  }
}

async function commitThreadTranscript(token, turns, hasMore, { preserve = false, scrollMode, skipFindHighlights = false } = {}) {
  if (token !== STATE.loadingThreadToken) return false;
  const context = STATE.active;
  const language = CUR_LANG;
  const sequence = ++transcriptRenderSequence;
  const current = () => token === STATE.loadingThreadToken && context === STATE.active && sequence === transcriptRenderSequence;
  const feed = $("#chatFeed");
  const scroll = $("#feedScroll");
  const existing = preserve ? Array.from(feed.children) : [];
  const oldRows = new Map(existing.map((el) => [el.dataset.key, el]));
  let oldIdentities = null;
  const getOldIdentities = () => {
    if (oldIdentities) return oldIdentities;
    oldIdentities = new Map();
    for (const old of existing) {
      const id = getRowIdentity(old);
      if (!id) continue;
      if (!oldIdentities.has(id)) oldIdentities.set(id, { rows: [], cursor: 0 });
      oldIdentities.get(id).rows.push(old);
    }
    return oldIdentities;
  };
  const claimed = new Set();
  const items = Array.isArray(turns) ? transcriptItems(turns) : [];
  const template = document.createElement("template");
  const canBatchParse = typeof document.createDocumentFragment === "function";
  const nextRows = [];
  const stateTransfers = [];
  let pendingBatch = [];
  const flushPendingBatch = () => {
    if (!pendingBatch.length) return;
    if (canBatchParse && pendingBatch.length > 1) {
      let html = "";
      for (let i = 0; i < pendingBatch.length; i++) html += pendingBatch[i].html;
      template.innerHTML = html;
      const nodes = Array.from(template.content.children);
      if (nodes.length === pendingBatch.length) {
        for (let i = 0; i < pendingBatch.length; i++) {
          const entry = pendingBatch[i];
          const next = nodes[i];
          next.__k1ttyItem = { ...entry.item, actions: entry.item.actions?.slice() };
          if (entry.identity !== undefined) next.__k1ttyIdentity = entry.identity;
          next.__k1ttyLanguage = language;
          if (entry.old) stateTransfers.push({ old: entry.old, next });
          nextRows[entry.slot] = next;
        }
        pendingBatch = [];
        return;
      }
    }
    for (let i = 0; i < pendingBatch.length; i++) {
      const entry = pendingBatch[i];
      template.innerHTML = entry.html;
      const next = template.content.firstElementChild;
      next.__k1ttyItem = { ...entry.item, actions: entry.item.actions?.slice() };
      if (entry.identity !== undefined) next.__k1ttyIdentity = entry.identity;
      next.__k1ttyLanguage = language;
      if (entry.old) stateTransfers.push({ old: entry.old, next });
      nextRows[entry.slot] = next;
    }
    pendingBatch = [];
  };
  let sliceStart = transcriptClock(), sliceItems = 0;
  if (items.length > 24) {
    await yieldTranscriptWork();
    if (!current()) return false;
    sliceStart = transcriptClock();
  }
  for (const item of items) {
    if (++sliceItems > 24 || transcriptClock() - sliceStart >= 6) {
      flushPendingBatch();
      await yieldTranscriptWork();
      if (!current()) return false;
      sliceStart = transcriptClock();
      sliceItems = 0;
    }
    const keyed = oldRows.get(String(item.key));
    if (keyed && !claimed.has(keyed) && sameTranscriptItem(keyed.__k1ttyItem, item) && keyed.__k1ttyLanguage === language) {
      claimed.add(keyed);
      nextRows.push(keyed);
      continue;
    }
    let identity = undefined;
    let old = null;
    if (preserve && existing.length) {
      identity = transcriptIdentity(item);
      const bucket = getOldIdentities().get(identity);
      while (bucket && bucket.cursor < bucket.rows.length && claimed.has(bucket.rows[bucket.cursor])) bucket.cursor++;
      const matched = bucket?.rows[bucket.cursor];
      old = keyed && getRowIdentity(keyed) === identity && !claimed.has(keyed)
        ? keyed
        : matched || (!claimed.has(keyed) ? keyed : null);
      if (old) claimed.add(old);
    }
    const slot = nextRows.length;
    nextRows.push(null);
    pendingBatch.push({ slot, item, identity, old, html: renderItemHTML(item, context.provider) });
  }
  flushPendingBatch();
  if (!current()) return false;
   
  if (CUR_LANG !== language) return commitThreadTranscript(token, turns, hasMore, { preserve, scrollMode, skipFindHighlights });
  if (!items.length) {
    template.innerHTML = (typeof turns === "string" && turns) || `<div class="list-empty">${esc(t("no_messages"))}</div>`;
    nextRows.push(...template.content.children);
  }
   
   
  for (const { old, next } of stateTransfers) {
    if (old.querySelector("details[open]")) {
      next.querySelector("details")?.setAttribute("open", "");
      if (typeof hydrateToolBlock === "function") hydrateToolBlock(next, { highlight: false });
    }
    if (old.querySelector(".clamp-bar") && !old.querySelector(".msg-body.clamped")) {
      if (typeof hydrateClampedBody === "function") hydrateClampedBody(next);
      next.querySelector(".msg-body")?.classList.remove("clamped");
      const clamp = next.querySelector('[data-act="clamp"]');
      if (clamp) clamp.innerHTML = `${ico("chev-up")}<span>${esc(t("collapse"))}</span>`;
    }
  }
  const anchor = preserve ? captureTranscriptAnchor() : null;
  if (!preserve && typeof document.createDocumentFragment === "function") {
    feed.textContent = "";
    const frag = document.createDocumentFragment();
    for (const next of nextRows) frag.appendChild(next);
    feed.appendChild(frag);
  } else {
    const keep = new Set(nextRows);
    for (const row of Array.from(feed.children)) if (!keep.has(row)) row.remove();
    let cursor = feed.firstElementChild;
    for (const next of nextRows) {
      if (next === cursor) cursor = cursor.nextElementSibling;
      else feed.insertBefore(next, cursor);
    }
    while (cursor) {
      const next = cursor.nextElementSibling;
      cursor.remove();
      cursor = next;
    }
  }
  feed.classList.remove("thread-swap-preparing");
  feedRowMap.clear();
  for (const next of nextRows) {
    if (next.dataset?.key) feedRowMap.set(next.dataset.key, next);
  }
  if (typeof activeFindEl !== "undefined" && activeFindEl) {
    const remapped = activeFindEl.dataset?.key ? (feedRowMap.get(activeFindEl.dataset.key) || null) : null;
    if (remapped) {
      activeFindEl = remapped;
      activeFindEl.classList.add("find-active");
    } else {
      activeFindEl = null;
    }
  }
  if (typeof window !== "undefined" && window.katex?.renderToString && feed.querySelector?.(".md-math.is-raw")) hydrateRawMath(feed);
  if (!skipFindHighlights && typeof applyThreadSearchHighlights === "function") {
    const findBar = $("#threadSearchBar");
    if (findBar && !findBar.classList.contains("hidden")) {
      applyThreadSearchHighlights($("#threadSearchInput")?.value || "", threadFindWholeWord, activeFindEl);
    }
  }
  renderMoreBar(hasMore);
  const resolvedScroll = scrollMode ?? (preserve ? "preserve" : "bottom");
  if (resolvedScroll === "preserve") {
    cancelBottomSettle();
    restoreTranscriptAnchor(anchor, { settle: true, token, context });
  } else if (resolvedScroll === "bottom") {
    scrollFeedToBottom(token, context);
  }
  if (typeof feedScrollbar !== "undefined") {
    if (typeof feedScrollbar?.reset === "function") feedScrollbar.reset();
    else feedScrollbar?.update();
  }
  updateScrollBtn();
  if (STATE.active) STATE.active.hasRendered = true;
  if (typeof syncMsgSelectDom === "function") syncMsgSelectDom();
  if (typeof updateThreadSelectBtn === "function") updateThreadSelectBtn();
  if (!preserve && items.length <= 80) animateTranscriptEntry();
  return true;
}

function requestTranscriptPage(context, includeTools, before, limit = 80) {
  const data = { limit, include_tools: includeTools };
  if (before != null) data.before = before;
  if (context.readonlyBackup) {
    data.backup_dir = context.backupDir;
    return rpc("backup_entries", context.provider, data);
  }
  data.cid = context.id;
  return rpc("entries", context.provider, data);
}

async function readTranscriptRange(context, includeTools, targetMessages, token) {
  let result = null;
  let before = null;
  let count = 0;
  const turns = [];
  const cursors = new Set();
  do {
    const page = await requestTranscriptPage(context, includeTools, before, Math.min(150, Math.max(1, targetMessages - count)));
    if (token !== STATE.loadingThreadToken || STATE.active !== context) return null;
    if (!result) result = { ...page };
    turns.unshift(...(page.turns || []));
    count += Number(page.page_msgs) || 0;
    result.cursor = page.cursor;
    result.has_more = !!page.has_more;
    before = page.cursor;
    if (!page.has_more || before == null || count >= targetMessages) break;
    if (cursors.has(String(before))) throw new Error(t("err_op"));
    cursors.add(String(before));
  } while (true);
  result.turns = turns;
  result.page_msgs = count;
  if (/^загружено:/.test(result.total_label || "")) result.total_label = `загружено: ${count}`;
  return result;
}

function rememberTranscript(context, showSys, response) {
  context.transcriptCache ||= new Map();
  context.transcriptCache.set(showSys, response);
  context.renderedShowSys = showSys;
  if (!context.readonlyBackup && !response?.has_newer && !transcriptMutationPending(context) && (Number(response?.page_msgs) || 0) <= 85) {
    setThreadCache(context.provider, context.id, showSys, response);
  }
}

async function applyTranscriptResponse(response, { preserve = false, showSys = STATE.showSys, scrollMode, windowKey, skipFindHighlights = false } = {}) {
  const active = STATE.active;
  const token = STATE.loadingThreadToken;
  if (!active) return false;
  if (!await commitThreadTranscript(token, response.turns || [], !!response.has_more, { preserve, scrollMode, skipFindHighlights })) return false;
  if (active !== STATE.active || token !== STATE.loadingThreadToken) return false;
  STATE.cursor = response.cursor;
  STATE.loadedMsgs = response.page_msgs || 0;
  active.lastTurns = response.turns || [];
  active.needsRefresh = false;
  active.hasMore = !!response.has_more;
  active.hasNewer = !!response.has_newer;
  active.windowKey = active.hasNewer ? (windowKey || active.windowKey || null) : null;
  if (typeof renderNewerBar === "function") renderNewerBar(active.hasNewer);
  active.totalLabel = response.total_label || "";
  if (!active.readonlyBackup) {
    active.writable = response.writable !== false;
    active.fileLocked = !!response.file_locked;
    active.lockReason = response.lock_reason || "";
    active.liveUnlocked = !!response.live_unlocked;
    active.presenceLocked = !!response.presence_locked;
    active.canUnlockDb = !!response.can_unlock_db;
    active.canRestartHub = !!response.can_restart_hub;
    active.blockedInfo = response.blocked_info || null;
    if (response.block_presets?.length) LOCK_PRESETS = response.block_presets;
    updateThreadLockBtn();
    refreshStatusBadge();
  }
  rememberTranscript(active, showSys, response);
  if (active.blockedInfo?.is_blocked) showUnlockerCard(active.blockedInfo);
  else hideUnlockerCard();
  return true;
}

async function refreshCurrentTranscript({ filterOnly = false, force = false } = {}) {
  const context = STATE.active;
  if (!context || (!context.hasRendered && !force) || transcriptMutationPending(context)) return;
  const sc = $("#feedScroll");
  const wasAtBottom = !!(context.hasRendered && !context.hasNewer && sc && (sc.scrollHeight - sc.scrollTop - sc.clientHeight) <= 140);
  const showSys = STATE.showSys;
  const previouslyShown = context.renderedShowSys ?? showSys;
  const targetMessages = Math.max(45, STATE.loadedMsgs || 0);
  const token = ++STATE.loadingThreadToken;
  const cached = filterOnly ? context.transcriptCache?.get(showSys) : null;
  if (!filterOnly) context.transcriptCache?.clear();
  beginThreadTransition(token, { update: !!context.hasRendered });
  if (filterOnly) $("#toggleSysBtn").setAttribute("aria-busy", "true");
  try {
    const anchorKey = context.hasNewer && !context.readonlyBackup ? context.windowKey : null;
    let response = cached && (cached.page_msgs >= (STATE.loadedMsgs || 0) || !cached.has_more)
      ? cached
      : null;
    if (!response) {
      response = anchorKey
        ? await rpc("entries", context.provider, {
            cid: context.id,
            around_key: String(anchorKey),
            limit: Math.min(150, targetMessages),
            include_tools: showSys,
          })
        : await readTranscriptRange(context, showSys, targetMessages, token);
    }
    if (!response || token !== STATE.loadingThreadToken || STATE.active !== context) return;
    await applyTranscriptResponse(response, {
      preserve: !!context.hasRendered,
      showSys,
      scrollMode: wasAtBottom && !response.has_newer ? "bottom" : undefined,
      windowKey: response.has_newer ? anchorKey : null,
    });
  } catch (error) {
    if (token !== STATE.loadingThreadToken || STATE.active !== context) return;
    STATE.showSys = previouslyShown;
    syncSysButton();
    if (!context.hasRendered) {
      await commitThreadTranscript(token, `<div class="note err">${ico("alert")}<span>${esc(error.message)}</span></div>`, false);
    }
    if (token !== STATE.loadingThreadToken || STATE.active !== context) return;
    toast(error.message, "err");
  } finally {
    finishThreadTransition(token);
  }
}

async function refreshAfterTranscriptMutation(context) {
  if (!STATE.active || STATE.active.readonlyBackup) return;
  if (STATE.active.provider !== context.provider || STATE.active.id !== context.cid) return;
   
   
  STATE.active.needsRefresh = true;
  await refreshCurrentTranscript({ force: true });
}

async function openThread(provider, cid, { preserveSys = true } = {}) {
  if (STATE.active?.hasRendered && !STATE.active.readonlyBackup && STATE.active.provider === provider && STATE.active.id === cid) {
    if (!preserveSys) { STATE.showSys = false; syncSysButton(); }
    return refreshCurrentTranscript();
  }
  const conv = findConvByKey(provider, cid);
  const title = conv ? conv.title : cid;
  STATE.active = { provider, id: cid, title, writable: conv ? conv.writable : true, readonlyBackup: false };
  if (!preserveSys) STATE.showSys = false;

  const token = ++STATE.loadingThreadToken;
  threadJumpSeq++;
  history.replaceState(null, "", `#${provider}/${encodeURIComponent(cid)}`);
  if (isMobile()) toggleDrawer(false);

  $("#overviewPane").classList.add("hidden");
  $("#chatWrap").classList.remove("hidden");
  document.body.classList.add("view-chat");
  overviewScrollbar?.update();
  $("#backupBanner").classList.add("hidden");
  subagentDrawerOpen = false;
  if (expandConvAncestors(provider, cid)) renderSidebar();
  renderSubagentBanner(conv);

  const badge = $("#threadProvBadge");
  badge.innerHTML = aiImg(provider);
  badge.classList.remove("hidden");
  const titleEl = $("#threadTitle");
  titleEl.textContent = title;
  titleEl.classList.add("is-thread");
  titleEl.title = PRIVACY_ON ? "" : title;

  $("#toggleSysBtn").classList.remove("hidden");
  $("#threadConvertBtn").classList.remove("hidden");
  $("#threadExportBtn").classList.remove("hidden");
  $("#threadBackupsBtn").classList.remove("hidden");
  $("#threadReloadBtn").classList.remove("hidden");
  $("#threadFindBtn")?.classList.remove("hidden");
  closeThreadSearch();
  renderNewerBar(false);
  $("#topThreadSep").classList.remove("hidden");
  $("#threadLockBtn").classList.toggle("hidden", provider !== "codex");
  exitMsgSelectMode();
  updateThreadNoticesBtn();
  updateThreadSelectBtn();
  renderInspectorMeta(provider, cid, conv);
  syncInspectorDrawer();
  lastContextStats = null;
  const tokPill = $("#threadTokenPill");
  if (tokPill) {
    tokPill.classList.add("hidden");
    tokPill.classList.remove("is-warn", "is-heavy");
  }
  syncOptionalHeaderTools();
  hideUnlockerCard();
  syncSysButton();
  refreshStatusBadge();
  syncSidebarSelection();

  const showSysAtOpen = STATE.showSys;
  const cachedResp = !transcriptMutationPending({ provider, cid })
    ? getThreadCache(provider, cid, showSysAtOpen)
    : null;
  const triggerStats = () => {
    if (token !== STATE.loadingThreadToken || STATE.active?.provider !== provider || STATE.active?.id !== cid) return;
    const prefs = window.K1ttyAppearance?.getSettings?.();
    if (!prefs || prefs.showTokenCounter !== false) {
      scheduleContextStats(provider, cid, token);
    }
  };

  if (cachedResp) {
    const freshPromise = rpc("entries", provider, { cid, limit: 45, include_tools: showSysAtOpen });
    freshPromise.catch(() => {});
    const applied = await applyTranscriptResponse(cachedResp, { preserve: false, showSys: showSysAtOpen, scrollMode: "bottom" });
    if (!applied || token !== STATE.loadingThreadToken || STATE.active?.provider !== provider || STATE.active?.id !== cid) return;
    triggerStats();
    freshPromise.then(async (fresh) => {
      if (token !== STATE.loadingThreadToken || STATE.active?.provider !== provider || STATE.active?.id !== cid) return;
      if (STATE.showSys !== showSysAtOpen || transcriptMutationPending({ provider, cid })) return;
      setThreadCache(provider, cid, showSysAtOpen, fresh);
      if (!sameTranscriptResponse(cachedResp, fresh)) {
        const sc = $("#feedScroll");
        const atBot = !!(sc && !STATE.active.hasNewer && (sc.scrollHeight - sc.scrollTop - sc.clientHeight) <= 140);
        await applyTranscriptResponse(fresh, {
          preserve: true,
          showSys: showSysAtOpen,
          scrollMode: atBot && !fresh.has_newer ? "bottom" : undefined,
        });
      }
    }).catch(() => {});
    return;
  }

  beginThreadTransition(token);
  try {
    const r = await rpc("entries", provider, { cid, limit: 45, include_tools: showSysAtOpen });
    if (token !== STATE.loadingThreadToken) return;
    const applied = await applyTranscriptResponse(r);
    if (applied) triggerStats();
  } catch (e) {
    if (token !== STATE.loadingThreadToken) return;
    await commitThreadTranscript(token, `<div class="note err">${ico("alert")}<span>${esc(e.message)}</span></div>`, false);
    if (token !== STATE.loadingThreadToken) return;
    $("#moreWrap").innerHTML = "";
  } finally {
    finishThreadTransition(token);
  }
}

async function openBackupResearch(provider, backupDir, backupName, title, { preserveSys = false } = {}) {
  if (STATE.active?.hasRendered && STATE.active.readonlyBackup && STATE.active.provider === provider && STATE.active.backupDir === backupDir) {
    closeModal("bkModal");
    if (!preserveSys) { STATE.showSys = false; syncSysButton(); }
    return refreshCurrentTranscript();
  }
  const prevLive = STATE.active && !STATE.active.readonlyBackup
    ? { provider: STATE.active.provider, id: STATE.active.id }
    : (STATE.active?.prevLive || null);
  STATE.active = {
    provider,
    id: backupDir,
    title: title || backupName,
    writable: false,
    readonlyBackup: true,
    backupDir,
    backupName,
    prevLive,
  };
  if (!preserveSys) STATE.showSys = false;

  const token = ++STATE.loadingThreadToken;
  threadJumpSeq++;
  closeModal("bkModal");
  if (isMobile()) toggleDrawer(false);

  $("#overviewPane").classList.add("hidden");
  $("#chatWrap").classList.remove("hidden");
  document.body.classList.add("view-chat");
  overviewScrollbar?.update();
  $("#backupBanner").classList.remove("hidden");
  $("#subagentBanner")?.classList.add("hidden");
  $("#backupBannerName").textContent = backupName || "";
  syncRunningGuard();

  const badge = $("#threadProvBadge");
  badge.innerHTML = aiImg(provider);
  badge.classList.remove("hidden");
  const titleEl = $("#threadTitle");
  titleEl.textContent = title || backupName;
  titleEl.classList.add("is-thread");
  titleEl.title = PRIVACY_ON ? "" : (title || backupName);

  $("#threadStatusBtn").classList.add("hidden");
  $("#threadTokenPill")?.classList.add("hidden");
  $("#threadSlimBtn")?.classList.add("hidden");
  $("#threadFindBtn")?.classList.add("hidden");
  closeThreadSearch();
  $("#threadLockBtn").classList.add("hidden");
  $("#threadTasksBtn")?.classList.add("hidden");
  $("#threadNoticesBtn").classList.add("hidden");
  $("#threadSelectBtn")?.classList.add("hidden");
  exitMsgSelectMode();
  $("#threadConvertBtn").classList.add("hidden");
  $("#threadExportBtn").classList.add("hidden");
  $("#threadBackupsBtn").classList.add("hidden");
  $("#threadReloadBtn").classList.add("hidden");
  $("#toggleSysBtn").classList.remove("hidden");
  renderInspectorMeta(provider, backupName, null);
  syncInspectorDrawer();
  $("#topThreadSep").classList.remove("hidden");
  hideUnlockerCard();
  syncSysButton();
  refreshStatusBadge();
  syncSidebarSelection();

  beginThreadTransition(token);
  try {
    const r = await rpc("backup_entries", provider, {
      backup_dir: backupDir,
      limit: 45,
      include_tools: STATE.showSys,
    });
    if (token !== STATE.loadingThreadToken) return;
    STATE.active.title = r.title || title || backupName;
    titleEl.textContent = STATE.active.title;
    titleEl.title = PRIVACY_ON ? "" : STATE.active.title;
    await applyTranscriptResponse(r);
  } catch (e) {
    if (token !== STATE.loadingThreadToken) return;
    await commitThreadTranscript(token, `<div class="note err">${ico("alert")}<span>${esc(e.message)}</span></div>`, false);
    if (token !== STATE.loadingThreadToken) return;
    $("#moreWrap").innerHTML = "";
  } finally {
    finishThreadTransition(token);
  }
}

function renderMoreBar(hasMore) {
  const mw = $("#moreWrap");
  if (hasMore) {
    mw.innerHTML = `<button class="btn" id="moreBtn">${ico("arrow-up")}<span>${esc(t("load_more"))}</span></button>`;
    $("#moreBtn").onclick = loadMore;
  } else {
    mw.innerHTML = `<span class="start-line">${esc(t("start_line"))}</span>`;
  }
}

function renderNewerBar(hasNewer) {
  const nw = $("#newerWrap");
  if (!nw) return;
  if (hasNewer) {
    nw.classList.remove("hidden");
    nw.innerHTML = `<button class="btn" id="jumpLatestBtn">${ico("arrow-down")}<span>${esc(t("jump_latest"))}</span></button>`;
    $("#jumpLatestBtn").onclick = jumpToLatestMessages;
  } else {
    nw.classList.add("hidden");
    nw.innerHTML = "";
  }
}

async function jumpToLatestMessages() {
  const context = STATE.active;
  if (!context || context.loading || context.paging || transcriptMutationPending(context)) return;
  const token = ++STATE.loadingThreadToken;
  const showSys = STATE.showSys;
  context.paging = true;
  beginThreadTransition(token, { update: true });
  try {
    const r = await requestTranscriptPage(context, showSys, null);
    if (token !== STATE.loadingThreadToken || STATE.active !== context) return;
    await applyTranscriptResponse(r, { preserve: false, showSys, scrollMode: "bottom" });
    if (typeof feedScrollbar !== "undefined") feedScrollbar?.update();
  } catch (e) {
    if (token === STATE.loadingThreadToken && STATE.active === context) {
      toast(e.message, "err");
    }
  } finally {
    context.paging = false;
    finishThreadTransition(token);
  }
}

async function loadMore() {
  const context = STATE.active;
  if (!context || context.loading || context.paging || transcriptMutationPending(context) || STATE.cursor == null) return;
  cancelBottomSettle();
  const token = STATE.loadingThreadToken;
  const before = STATE.cursor;
  const showSys = STATE.showSys;
  const language = CUR_LANG;
  context.paging = true;
  const btn = $("#moreBtn");
  if (btn) {
    btn.disabled = true;
    btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("loading"))}</span>`;
  }
  try {
    const r = await requestTranscriptPage(context, showSys, before);
    if (token !== STATE.loadingThreadToken || STATE.active !== context || STATE.showSys !== showSys) return;
    const feed = $("#chatFeed");
    const scroll = $("#feedScroll");
    const newTurns = r.turns || [];
    const newItems = transcriptItems(newTurns);
    const template = document.createElement("template");
    const canBatchParse = typeof document.createDocumentFragment === "function";
    const newRows = [];
    let pendingBatch = [];
    const flushPendingBatch = () => {
      if (!pendingBatch.length) return;
      if (canBatchParse && pendingBatch.length > 1) {
        let html = "";
        for (let i = 0; i < pendingBatch.length; i++) html += pendingBatch[i].html;
        template.innerHTML = html;
        const nodes = Array.from(template.content.children);
        if (nodes.length === pendingBatch.length) {
          for (let i = 0; i < pendingBatch.length; i++) {
            const entry = pendingBatch[i];
            const next = nodes[i];
            next.__k1ttyItem = { ...entry.item, actions: entry.item.actions?.slice() };
            next.__k1ttyLanguage = language;
            newRows[entry.slot] = next;
          }
          pendingBatch = [];
          return;
        }
      }
      for (let i = 0; i < pendingBatch.length; i++) {
        const entry = pendingBatch[i];
        template.innerHTML = entry.html;
        const next = template.content.firstElementChild;
        if (!next) continue;
        next.__k1ttyItem = { ...entry.item, actions: entry.item.actions?.slice() };
        next.__k1ttyLanguage = language;
        newRows[entry.slot] = next;
      }
      pendingBatch = [];
    };
    let sliceStart = transcriptClock();
    let sliceCount = 0;
    for (const item of newItems) {
      if (sliceCount >= 16 || transcriptClock() - sliceStart > 6) {
        flushPendingBatch();
        await yieldTranscriptWork();
        if (token !== STATE.loadingThreadToken || STATE.active !== context || STATE.showSys !== showSys) return;
        sliceStart = transcriptClock();
        sliceCount = 0;
      }
      if (feedRowMap.has(String(item.key))) {
        continue;
      }
      sliceCount++;
      const slot = newRows.length;
      newRows.push(null);
      pendingBatch.push({ slot, item, html: renderItemHTML(item, context.provider) });
    }
    flushPendingBatch();
    const resolvedNewRows = newRows.filter(Boolean);
    const prevHeight = scroll ? scroll.scrollHeight : 0;
    const prevTop = scroll ? scroll.scrollTop : 0;
    if (scroll?.style) scroll.style.overflowAnchor = "none";
    if (resolvedNewRows.length) {
      if (typeof document.createDocumentFragment === "function") {
        const frag = document.createDocumentFragment();
        for (let i = 0; i < resolvedNewRows.length; i++) {
          const next = resolvedNewRows[i];
          frag.appendChild(next);
          if (next.dataset?.key) feedRowMap.set(next.dataset.key, next);
        }
        feed.insertBefore(frag, feed.firstElementChild);
      } else {
        let anchor = feed.firstElementChild;
        for (let i = resolvedNewRows.length - 1; i >= 0; i--) {
          const next = resolvedNewRows[i];
          feed.insertBefore(next, anchor);
          anchor = next;
          if (next.dataset?.key) feedRowMap.set(next.dataset.key, next);
        }
      }
      if (typeof window !== "undefined" && window.katex?.renderToString && feed.querySelector?.(".md-math.is-raw")) hydrateRawMath(feed);
    }
    renderMoreBar(!!r.has_more);
    const addedHeight = scroll ? scroll.scrollHeight - prevHeight : 0;
    let turns = [...newTurns, ...(context.lastTurns || [])];
    let loadedCount = STATE.loadedMsgs + (r.page_msgs || 0);
    const trimCap = Math.max(180, resolvedNewRows.length + 40);
    if (typeof document.createDocumentFragment === "function" && feed.children.length > trimCap + 40) {
      while (feed.children.length > trimCap) {
        const last = feed.lastElementChild;
        if (!last) break;
        const k = last.dataset?.key;
        if (k) feedRowMap.delete(k);
        last.remove();
      }
      const trimmedTurns = [];
      let msgCount = 0;
      for (let ti = 0; ti < turns.length; ti++) {
        const turn = turns[ti];
        const items = turn.items || [];
        const keptItems = [];
        for (let ii = 0; ii < items.length; ii++) {
          const it = items[ii];
          if (feedRowMap.has(String(it.key))) {
            keptItems.push(it);
            if (it.kind === "user" || it.kind === "assistant") msgCount++;
          }
        }
        if (keptItems.length) {
          trimmedTurns.push({ ...turn, items: keptItems });
        }
      }
      turns = trimmedTurns;
      loadedCount = msgCount;
      const midRow = feed.children[Math.floor(feed.children.length / 2)];
      context.windowKey = midRow?.dataset?.key || feed.lastElementChild?.dataset?.key || context.windowKey || null;
      context.hasNewer = true;
      if (typeof renderNewerBar === "function") renderNewerBar(true);
    }
    if (typeof syncMsgSelectDom === "function") syncMsgSelectDom();
    if (typeof activeFindEl !== "undefined" && activeFindEl && !activeFindEl.isConnected) {
      activeFindEl = null;
    }
    if (scroll) {
      const nextTop = prevTop + addedHeight;
      const maxTop = Math.max(0, scroll.scrollHeight - scroll.clientHeight);
      scroll.scrollTop = Math.max(0, Math.min(maxTop, nextTop));
      const restoreAnchor = () => {
        if (scroll.style && STATE.active === context && !context.loading) scroll.style.overflowAnchor = "";
      };
      if (typeof requestAnimationFrame === "function") requestAnimationFrame(restoreAnchor);
      else setTimeout(restoreAnchor, 0);
    }
    if (typeof applyThreadSearchHighlights === "function") {
      const findBar = $("#threadSearchBar");
      if (findBar && !findBar.classList.contains("hidden")) {
        applyThreadSearchHighlights($("#threadSearchInput")?.value || "", threadFindWholeWord, activeFindEl);
      }
    }
    STATE.cursor = r.cursor;
    STATE.loadedMsgs = loadedCount;
    context.hasMore = !!r.has_more;
    context.lastTurns = turns;
    context.totalLabel = /^загружено:/.test(r.total_label || "") ? `загружено: ${STATE.loadedMsgs}` : (r.total_label || context.totalLabel || "");
    context.transcriptCache?.clear();
    rememberTranscript(context, showSys, { ...r, has_newer: !!context.hasNewer, total_label: context.totalLabel, page_msgs: STATE.loadedMsgs, turns: context.lastTurns });
    if (typeof feedScrollbar !== "undefined") {
      if (typeof feedScrollbar?.reset === "function") feedScrollbar.reset();
      else feedScrollbar?.update();
    }
    updateScrollBtn();
  } catch (e) {
    if (token !== STATE.loadingThreadToken || STATE.active !== context) return;
    toast(e.message, "err");
    renderMoreBar(context.hasMore);
  } finally {
    context.paging = false;
  }
}

function syncSysButton() {
  $("#toggleSysBtn").classList.toggle("active-toggle", STATE.showSys);
  $("#toggleSysBtn").setAttribute("aria-pressed", String(STATE.showSys));
}

function updateScrollBtn() {
  const sc = $("#feedScroll");
  const btn = $("#scrollBottomBtn");
  if (!sc || !btn) return;
  if (STATE.active?.hasNewer) {
    if (btn.classList.contains("hidden")) btn.classList.remove("hidden");
    return;
  }
  const metrics = typeof feedScrollbar?.getMetrics === "function" ? feedScrollbar.getMetrics() : null;
  const sh = metrics?.sh > 0 ? metrics.sh : sc.scrollHeight;
  const ch = metrics?.ch > 0 ? metrics.ch : sc.clientHeight;
  const dist = sh - sc.scrollTop - ch;
  const hidden = dist < 380;
  if (btn.classList.contains("hidden") !== hidden) btn.classList.toggle("hidden", hidden);
}
let scrollButtonFrame = 0;
let scrollIdleTimer = 0;
let feedIsScrolling = false;
const feedScrollEl = $("#feedScroll");
const chatFeedEl = $("#chatFeed");
const drawerTgTrackEl = $(".drawer-tg-track");
for (const evName of ["wheel", "pointerdown", "touchstart", "keydown"]) {
  feedScrollEl?.addEventListener(evName, cancelBottomSettle, { passive: true });
}
function setThemeCatPaused(paused) {
  const dock = document.getElementById("themeCatDock");
  if (dock && (paused ? !dock.hidden : dock.classList.contains("is-paused"))) {
    dock.classList.toggle("is-paused", paused);
  }
  const backdrop = document.getElementById("themeCatBackdrop");
  if (backdrop && (paused ? !backdrop.hidden : backdrop.classList.contains("is-paused"))) {
    backdrop.classList.toggle("is-paused", paused);
  }
}
feedScrollEl?.addEventListener("scroll", () => {
  if (!feedIsScrolling) {
    feedIsScrolling = true;
    chatFeedEl?.classList.add("is-scrolling");
    setThemeCatPaused(true);
    drawerTgTrackEl?.classList.add("is-paused");
  }
  if (scrollIdleTimer) clearTimeout(scrollIdleTimer);
  scrollIdleTimer = setTimeout(() => {
    scrollIdleTimer = 0;
    feedIsScrolling = false;
    chatFeedEl?.classList.remove("is-scrolling");
    setThemeCatPaused(false);
    drawerTgTrackEl?.classList.remove("is-paused");
    updateScrollBtn();
    feedScrollbar?.update?.();
  }, 120);
  if (!scrollButtonFrame) {
    scrollButtonFrame = requestAnimationFrame(() => {
      scrollButtonFrame = 0;
      updateScrollBtn();
      const sc = feedScrollEl;
      if (
        sc
        && STATE.active?.hasMore
        && !STATE.active.paging
        && !STATE.active.loading
        && !transcriptMutationPending()
        && STATE.cursor != null
        && !contextLoadingGuard
        && !marqueeActive
        && sc.scrollTop < 220
      ) {
        const metrics = typeof feedScrollbar?.getMetrics === "function" ? feedScrollbar.getMetrics() : null;
        const sh = metrics?.sh > 0 ? metrics.sh : sc.scrollHeight;
        const ch = metrics?.ch > 0 ? metrics.ch : sc.clientHeight;
        if (sh > ch + 120) loadMore();
      }
    });
  }
}, { passive: true });
function preferredScrollBehavior() {
  return document.documentElement.dataset.motion === "reduced" ? "auto" : "smooth";
}
$("#scrollBottomBtn").onclick = () => {
  if (STATE.active?.hasNewer) {
    jumpToLatestMessages();
    return;
  }
  scrollFeedToBottom();
};

let editCtx = null;
const EDIT_DRAFTS = new Map();
const EDIT_DRAFTS_MAX = 20;
let editStatsRaf = 0;

function countLines(str) {
  if (!str) return 0;
  let count = 1;
  for (let i = 0; i < str.length; i++) {
    if (str.charCodeAt(i) === 10) count++;
  }
  return count;
}

function editDraftKey(ctx) {
  return ctx ? `${ctx.provider}:${ctx.cid}:${ctx.key}` : "";
}

function isEditDirty() {
  if (!editCtx?.ready || !editCtx.writable) return false;
  const ta = $("#editText");
  return !!ta && ta.value !== (editCtx.originalText ?? "");
}

function setEditTab(tab) {
  const isPrev = tab === "preview";
  const isDiff = tab === "diff";
  const ta = $("#editText");
  const prev = $("#editPreview");
  const diffEl = $("#editDiff");
  const wBtn = $("#editTabWrite");
  const pBtn = $("#editTabPreview");
  const dBtn = $("#editTabDiff");
  if (!ta || !prev) return;
  ta.classList.toggle("hidden", isPrev || isDiff);
  prev.classList.toggle("hidden", !isPrev);
  diffEl?.classList.toggle("hidden", !isDiff);
  wBtn?.classList.toggle("active", !isPrev && !isDiff);
  pBtn?.classList.toggle("active", isPrev);
  dBtn?.classList.toggle("active", isDiff);
  wBtn?.setAttribute("aria-selected", String(!isPrev && !isDiff));
  pBtn?.setAttribute("aria-selected", String(isPrev));
  dBtn?.setAttribute("aria-selected", String(isDiff));
  if (isPrev) {
    const val = ta.value;
    prev.innerHTML = val.trim()
      ? (val.length > LARGE_PLAIN_LIMIT ? `<pre class="md-large-plain">${esc(val)}</pre>` : fmtMarkdown(val))
      : `<div class="list-empty">${esc(t("edit_preview_empty"))}</div>`;
  } else if (isDiff && diffEl) {
    renderEditDiff(editCtx?.originalText ?? "", ta.value, diffEl);
  } else {
    ta.focus();
  }
}

function renderEditDiff(oldText, newText, container) {
  if (oldText === newText) {
    container.innerHTML = `<div class="list-empty">${esc(t("edit_diff_empty"))}</div>`;
    return;
  }
  const a = oldText.split("\n");
  const b = newText.split("\n");
  let prefix = 0;
  while (prefix < a.length && prefix < b.length && a[prefix] === b[prefix]) prefix++;
  let suffix = 0;
  while (suffix < a.length - prefix && suffix < b.length - prefix && a[a.length - 1 - suffix] === b[b.length - 1 - suffix]) suffix++;
  const ma = a.slice(prefix, a.length - suffix);
  const mb = b.slice(prefix, b.length - suffix);
  const ops = [];
  for (let i = Math.max(0, prefix - 3); i < prefix; i++) ops.push({ type: "eq", ln: i + 1, text: a[i] });
  if (ma.length * mb.length <= 220000) {
    const m = ma.length;
    const n = mb.length;
    const cols = n + 1;
    const dp = new Uint32Array((m + 1) * cols);
    for (let i = m - 1; i >= 0; i--) {
      const rowOff = i * cols;
      const nextRowOff = rowOff + cols;
      const ai = ma[i];
      for (let j = n - 1; j >= 0; j--) {
        if (ai === mb[j]) {
          dp[rowOff + j] = dp[nextRowOff + j + 1] + 1;
        } else {
          const down = dp[nextRowOff + j];
          const right = dp[rowOff + j + 1];
          dp[rowOff + j] = down >= right ? down : right;
        }
      }
    }
    let i = 0, j = 0;
    while (i < m || j < n) {
      if (i < m && j < n && ma[i] === mb[j]) {
        ops.push({ type: "eq", ln: prefix + j + 1, text: mb[j] });
        i++; j++;
      } else if (j < n && (i === m || dp[i * cols + j + 1] >= dp[(i + 1) * cols + j])) {
        ops.push({ type: "add", ln: prefix + j + 1, text: mb[j] });
        j++;
      } else {
        ops.push({ type: "del", ln: prefix + i + 1, text: ma[i] });
        i++;
      }
    }
  } else {
    for (let i = 0; i < ma.length; i++) ops.push({ type: "del", ln: prefix + i + 1, text: ma[i] });
    for (let j = 0; j < mb.length; j++) ops.push({ type: "add", ln: prefix + j + 1, text: mb[j] });
  }
  for (let i = 0; i < Math.min(3, suffix); i++) {
    const idx = b.length - suffix + i;
    ops.push({ type: "eq", ln: idx + 1, text: b[idx] });
  }
  let added = 0, removed = 0;
  const keep = new Uint8Array(ops.length);
  for (let i = 0; i < ops.length; i++) {
    const tpe = ops[i].type;
    if (tpe === "add") added++;
    else if (tpe === "del") removed++;
    else continue;
    const lo = Math.max(0, i - 3);
    const hi = Math.min(ops.length - 1, i + 3);
    for (let k = lo; k <= hi; k++) keep[k] = 1;
  }
  const rows = [];
  let skipping = false;
  for (let i = 0; i < ops.length; i++) {
    if (!keep[i]) {
      if (!skipping) {
        let skipCount = 0;
        for (let k = i; k < ops.length && !keep[k]; k++) skipCount++;
        rows.push(`<div class="edit-diff-row edit-diff-gap"><span class="edit-diff-ln">...</span><span class="edit-diff-sign"></span><span>${skipCount}</span></div>`);
        skipping = true;
      }
      continue;
    }
    skipping = false;
    const op = ops[i];
    const cls = op.type === "add" ? " is-add" : op.type === "del" ? " is-del" : "";
    const sign = op.type === "add" ? "+" : op.type === "del" ? "-" : " ";
    rows.push(`<div class="edit-diff-row${cls}"><span class="edit-diff-ln">${op.ln}</span><span class="edit-diff-sign">${sign}</span><span>${esc(op.text)}</span></div>`);
  }
  container.innerHTML = `<div class="edit-diff-head"><span class="edit-diff-add-cnt">+${added}</span><span class="edit-diff-del-cnt">-${removed}</span></div>${rows.join("")}`;
}

let editFindMatches = [];
let editFindCursor = -1;

function toggleEditFindBar(open) {
  const bar = $("#editFindBar");
  const btn = $("#editFindBtn");
  if (!bar) return;
  const next = open ?? bar.classList.contains("hidden");
  bar.classList.toggle("hidden", !next);
  btn?.classList.toggle("active-toggle", next);
  btn?.setAttribute("aria-pressed", String(next));
  if (next) {
    setEditTab("write");
    const ta = $("#editText");
    const sel = ta && ta.selectionEnd > ta.selectionStart ? ta.value.slice(ta.selectionStart, ta.selectionEnd) : "";
    const inp = $("#editFindInput");
    if (inp) {
      if (sel && !sel.includes("\n") && sel.length <= 80) inp.value = sel;
      inp.focus();
      inp.select();
      updateEditFindMatches(false);
    }
  } else {
    editFindMatches = [];
    editFindCursor = -1;
    $("#editText")?.focus();
  }
}

function updateEditFindMatches(jump = false) {
  const ta = $("#editText");
  const q = $("#editFindInput")?.value || "";
  const countEl = $("#editFindCount");
  editFindMatches = [];
  editFindCursor = -1;
  if (!ta || !q) {
    if (countEl) countEl.textContent = "";
    return;
  }
  const hay = ta.value.toLowerCase();
  const needle = q.toLowerCase();
  let idx = 0;
  while (idx <= hay.length) {
    const hit = hay.indexOf(needle, idx);
    if (hit === -1) break;
    editFindMatches.push(hit);
    idx = hit + Math.max(1, needle.length);
  }
  if (!editFindMatches.length) {
    if (countEl) countEl.textContent = "0";
    return;
  }
  if (jump) {
    jumpEditFind(1);
  } else if (countEl) {
    countEl.textContent = `0 / ${editFindMatches.length}`;
  }
}

function jumpEditFind(dir) {
  const ta = $("#editText");
  const q = $("#editFindInput")?.value || "";
  const countEl = $("#editFindCount");
  if (!ta || !q) return;
  if (!editFindMatches.length) updateEditFindMatches(false);
  if (!editFindMatches.length) return;
  editFindCursor = editFindCursor < 0
    ? (dir >= 0 ? 0 : editFindMatches.length - 1)
    : (editFindCursor + dir + editFindMatches.length) % editFindMatches.length;
  const start = editFindMatches[editFindCursor];
  const end = start + q.length;
  ta.focus();
  ta.setSelectionRange(start, end);
  const lineIdx = start > 0 ? countLines(ta.value.slice(0, start)) - 1 : 0;
  const totalLines = Math.max(1, countLines(ta.value));
  ta.scrollTop = Math.max(0, (lineIdx / totalLines) * ta.scrollHeight - ta.clientHeight * 0.35);
  if (countEl) countEl.textContent = `${editFindCursor + 1} / ${editFindMatches.length}`;
}

function replaceEditMatch(all = false) {
  const ta = $("#editText");
  const q = $("#editFindInput")?.value || "";
  const rep = $("#editReplaceInput")?.value ?? "";
  if (!ta || ta.readOnly || !q) return;
  if (all) {
    const hay = ta.value;
    const lower = hay.toLowerCase();
    const needle = q.toLowerCase();
    let out = "";
    let idx = 0;
    let count = 0;
    while (idx <= lower.length) {
      const hit = lower.indexOf(needle, idx);
      if (hit === -1) {
        out += hay.slice(idx);
        break;
      }
      out += hay.slice(idx, hit) + rep;
      idx = hit + needle.length;
      count++;
    }
    if (count > 0) {
      ta.value = out;
      syncEditMeta();
      updateEditFindMatches(false);
      toast(t("edit_replaced_all", { n: count }), "ok");
    }
    return;
  }
  if (!editFindMatches.length) updateEditFindMatches(false);
  if (!editFindMatches.length) return;
  if (editFindCursor < 0) jumpEditFind(1);
  const start = editFindMatches[editFindCursor];
  if (start == null) return;
  ta.setRangeText(rep, start, start + q.length, "end");
  const nextMin = start + rep.length;
  syncEditMeta();
  updateEditFindMatches(false);
  if (editFindMatches.length) {
    let nextIdx = editFindMatches.findIndex((pos) => pos >= nextMin);
    if (nextIdx < 0) nextIdx = 0;
    editFindCursor = nextIdx;
    jumpEditFind(0);
  }
}

function syncEditMeta() {
  const ta = $("#editText");
  const stats = $("#editStats");
  const dirtyPill = $("#editDirtyPill");
  const revertBtn = $("#editRevertBtn");
  const applyBtn = $("#editApplyBtn");
  if (!ta) return;
  const val = ta.value;
  const dirty = isEditDirty();
  if (stats) {
    const chars = val.length;
    const lines = countLines(val);
    const tok = Math.max(0, Math.round(chars / 4));
    stats.textContent = t("edit_stats", { chars: chars.toLocaleString(t("date_locale")), lines, tok });
  }
  dirtyPill?.classList.toggle("hidden", !dirty);
  if (revertBtn) revertBtn.disabled = !dirty || !!editCtx?.pending;
  const diffTabBtn = $("#editTabDiff");
  if (diffTabBtn) diffTabBtn.disabled = !dirty;
  if (applyBtn && editCtx?.ready && !editCtx.pending) {
    applyBtn.disabled = !editCtx.writable || !val.trim();
  }
  if (editCtx?.ready && editCtx.writable) {
    const dk = editDraftKey(editCtx);
    if (dirty) {
      EDIT_DRAFTS.delete(dk);
      EDIT_DRAFTS.set(dk, val);
      while (EDIT_DRAFTS.size > EDIT_DRAFTS_MAX) {
        EDIT_DRAFTS.delete(EDIT_DRAFTS.keys().next().value);
      }
    } else {
      EDIT_DRAFTS.delete(dk);
    }
  }
  if (!dirty) $("#editDiscardBar")?.classList.add("hidden");
}

function nudgeEditModal() {
  const box = $("#editModalBox");
  if (!box) return;
  box.classList.remove("edit-nudge");
  void box.offsetWidth;
  box.classList.add("edit-nudge");
}

function requestCloseEditModal(force = false) {
  if (editCtx?.pending) return;
  if (!force && isEditDirty()) {
    const bar = $("#editDiscardBar");
    if (bar && bar.classList.contains("hidden")) {
      bar.classList.remove("hidden");
      nudgeEditModal();
      return;
    }
  }
  if (editCtx) EDIT_DRAFTS.delete(editDraftKey(editCtx));
  $("#editDiscardBar")?.classList.add("hidden");
  closeModal("editModal");
}

function setEditExpanded(expanded, persist = true) {
  const box = $("#editModalBox");
  const btn = $("#editExpandBtn");
  box?.classList.toggle("is-expanded", !!expanded);
  if (btn) {
    btn.classList.toggle("active-toggle", !!expanded);
    btn.setAttribute("aria-pressed", String(!!expanded));
    const tip = expanded ? t("edit_shrink_tip") : t("edit_expand_tip");
    btn.title = tip;
    btn.setAttribute("aria-label", tip);
  }
  if (persist) {
    try { localStorage.setItem("k1tty_edit_expanded", expanded ? "1" : "0"); } catch {}
  }
}

async function openEdit(key) {
  if (!canMutateTranscript()) return;
  const { provider, id } = STATE.active;
  if (!guardNotRunning(provider)) return;
  const context = editCtx = { provider, cid: id, key, revision: null, originalText: "", ready: false, writable: false, pending: false };
  $("#editTitle").textContent = t("loading");
  $("#editText").value = "";
  $("#editText").readOnly = true;
  $("#editApplyBtn").disabled = true;
  $("#editDirtyPill")?.classList.add("hidden");
  $("#editDiscardBar")?.classList.add("hidden");
  $("#editFindBar")?.classList.add("hidden");
  $("#editFindBtn")?.classList.remove("active-toggle");
  $("#editFindBtn")?.setAttribute("aria-pressed", "false");
  if ($("#editTabDiff")) $("#editTabDiff").disabled = true;
  if ($("#editRevertBtn")) $("#editRevertBtn").disabled = true;
  if ($("#editStats")) $("#editStats").textContent = "";
  setEditTab("write");
  try {
    setEditExpanded(localStorage.getItem("k1tty_edit_expanded") === "1", false);
  } catch {
    setEditExpanded(false, false);
  }
  openModal("editModal");

  startLoad();
  try {
    const r = await rpc("edit_preview", provider, { cid: id, key });
    if (editCtx !== context || !$("#editModal").classList.contains("open")) return;
    context.revision = r.revision;
    context.originalText = r.text ?? "";
    context.ready = true;
    context.writable = !!r.writable;
    $("#editTitle").textContent = localizeKind(r.kind || t("edit"));
    const draft = EDIT_DRAFTS.get(editDraftKey(context));
    $("#editText").value = (context.writable && typeof draft === "string") ? draft : context.originalText;
    $("#editText").readOnly = !r.writable;
    $("#editApplyBtn").disabled = !r.writable || !$("#editText").value.trim();
    syncEditMeta();
    $("#editText").focus();
  } catch (e) {
    if (editCtx === context && $("#editModal").classList.contains("open")) {
      closeModal("editModal", { force: true });
      toast(e.message, "err");
    }
  } finally {
    stopLoad();
  }
}

async function applyEdit() {
  if (!editCtx?.ready || !editCtx.writable || editCtx.pending) return;
  const context = editCtx;
  const text = $("#editText").value;
  if (!text.trim()) { toast(t("toast_empty_text"), "err"); return; }
  if (!beginTranscriptMutation(context)) return;
  context.pending = true;
  $("#editDiscardBar")?.classList.add("hidden");
  const btn = $("#editApplyBtn");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("saving"))}</span>`;
  try {
    const r = await rpc("apply_edit", context.provider, {
      cid: context.cid,
      key: context.key,
      text,
      revision: context.revision,
      confirm: true,
    });
    const job = await waitJob(r.job_id);
    EDIT_DRAFTS.delete(editDraftKey(context));
    context.ready = false;
    context.pending = false;
    if (editCtx === context) closeModal("editModal", { force: true });
    if (STATE.active?.provider === context.provider && STATE.active.id === context.cid && STATE.active.hasNewer) {
      STATE.active.windowKey = context.key;
    }
    await finishTranscriptMutation(context, true);
    const rep = job.result || {};
    const hasWarn = Array.isArray(rep.warns) && rep.warns.some(Boolean);
    const hasLeak = Array.isArray(rep.leaks) && rep.leaks.length > 0;
    if (hasWarn || hasLeak) {
      showReport(t("saved"), rep);
    } else {
      const bdir = rep.backup || null;
      toast(
        t("saved"),
        "ok",
        bdir ? {
          label: t("toast_undo"),
          onClick: async () => {
            try {
              const rr = await rpc("restore", context.provider, { backup_dir: bdir, confirm: true });
              await waitJob(rr.job_id);
              toast(t("toast_restored"), "ok");
              const pRefresh = refreshAll(true);
              if (STATE.active?.provider === context.provider && STATE.active.id === context.cid) {
                await openThread(context.provider, context.cid, { preserveSys: true });
              }
              pRefresh.catch(() => {});
            } catch (err) {
              toast(err.message, "err");
            }
          },
        } : null
      );
    }
  } catch (e) {
    await finishTranscriptMutation(context, false);
    toast(e.message, "err");
  } finally {
    context.pending = false;
    if (editCtx === context) {
      btn.disabled = !context.ready || !context.writable;
      btn.innerHTML = `${ico("check")}<span>${esc(t("save"))}</span>`;
      syncEditMeta();
    }
  }
}
$("#editApplyBtn").onclick = applyEdit;
$("#editTabWrite")?.addEventListener("click", () => setEditTab("write"));
$("#editTabPreview")?.addEventListener("click", () => setEditTab("preview"));
$("#editTabDiff")?.addEventListener("click", () => setEditTab("diff"));
$("#editFindBtn")?.addEventListener("click", () => toggleEditFindBar());
$("#editFindCloseBtn")?.addEventListener("click", () => toggleEditFindBar(false));
$("#editFindInput")?.addEventListener("input", () => updateEditFindMatches(false));
$("#editFindInput")?.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter") {
    ev.preventDefault();
    jumpEditFind(ev.shiftKey ? -1 : 1);
  } else if (ev.key === "Escape") {
    ev.preventDefault();
    ev.stopPropagation();
    toggleEditFindBar(false);
  }
});
$("#editFindPrevBtn")?.addEventListener("click", () => jumpEditFind(-1));
$("#editFindNextBtn")?.addEventListener("click", () => jumpEditFind(1));
$("#editReplaceOneBtn")?.addEventListener("click", () => replaceEditMatch(false));
$("#editReplaceAllBtn")?.addEventListener("click", () => replaceEditMatch(true));
$("#editReplaceInput")?.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter") {
    ev.preventDefault();
    replaceEditMatch(ev.ctrlKey || ev.metaKey);
  } else if (ev.key === "Escape") {
    ev.preventDefault();
    ev.stopPropagation();
    toggleEditFindBar(false);
  }
});
$("#editExpandBtn")?.addEventListener("click", () => {
  const expanded = !$("#editModalBox")?.classList.contains("is-expanded");
  setEditExpanded(expanded, true);
});
$("#editRevertBtn")?.addEventListener("click", () => {
  if (!editCtx?.ready || editCtx.pending) return;
  $("#editText").value = editCtx.originalText ?? "";
  EDIT_DRAFTS.delete(editDraftKey(editCtx));
  syncEditMeta();
  if (!$("#editDiff")?.classList.contains("hidden")) setEditTab("write");
  else if (!$("#editPreview")?.classList.contains("hidden")) setEditTab("preview");
});
$("#editCopyBtn")?.addEventListener("click", () => {
  const btn = $("#editCopyBtn");
  const val = $("#editText")?.value ?? "";
  if (!val) return;
  window.K1ttyDesktop?.writeText?.(val)?.then(() => {
    if (!btn) return;
    btn.innerHTML = ico("check");
    setTimeout(() => { btn.innerHTML = ico("copy"); }, 1200);
  });
});
$("#editStayBtn")?.addEventListener("click", () => {
  $("#editDiscardBar")?.classList.add("hidden");
  $("#editText")?.focus();
});
$("#editDiscardConfirmBtn")?.addEventListener("click", () => requestCloseEditModal(true));
$("#editText")?.addEventListener("input", () => {
  if (editStatsRaf) return;
  editStatsRaf = requestAnimationFrame(() => {
    editStatsRaf = 0;
    syncEditMeta();
  });
});
$("#editText")?.addEventListener("keydown", (ev) => {
  if (ev.key === "Tab" && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
    ev.preventDefault();
    const ta = ev.target;
    const start = ta.selectionStart ?? 0;
    const end = ta.selectionEnd ?? start;
    ta.setRangeText("  ", start, end, "end");
    syncEditMeta();
  }
});

let LOCK_PRESETS = [
  {
    id: "safety",
    title: "Safety Guard",
    code: "misalignmentPolicyViolation",
    message: "This request was blocked by our safety systems. Reason: Potentially unintended activity.",
  },
  {
    id: "cyber",
    title: "Cyber Policy",
    code: "cyberPolicy",
    message: "This content was flagged for possible cybersecurity risk. If this seems wrong, try rephrasing your request.",
  },
  {
    id: "usage",
    title: "Usage Limit",
    code: "usageLimitExceeded",
    message: "You've hit your usage limit. Upgrade to Pro or try again later.",
  },
  {
    id: "overload",
    title: "Overloaded",
    code: "serverOverloaded",
    message: "Selected model is at capacity. Please try a different model.",
  },
  {
    id: "unauth",
    title: "Unauthorized",
    code: "unauthorized",
    message: "Your access token could not be refreshed.",
  },
  {
    id: "badreq",
    title: "Bad Request",
    code: "other",
    message: '{"detail":"Bad Request"}',
  },
];

function showUnlockerCard(info, scrollIntoView = false) {
  const card = $("#unlockerCard");
  const catTag = $("#unlockerCatTag");
  const codeTag = $("#unlockerCodeTag");
  const promptEl = $("#unlockerPrompt");
  const reasonEl = $("#unlockerReasonText");
  if (!card || !reasonEl) return;
  if (catTag) {
    const cat = localizeUnlockerCategory(info.category || "");
    catTag.textContent = cat;
    catTag.classList.toggle("hidden", !cat);
  }
  if (codeTag) {
    const code = info.code || "";
    codeTag.textContent = code;
    codeTag.classList.toggle("hidden", !code);
  }
  if (promptEl) {
    promptEl.textContent = localizeUnlockerPrompt(info);
  }
  const msg = (info.message || "").trim();
  reasonEl.textContent = msg;
  reasonEl.classList.toggle("hidden", !msg);
  card.classList.remove("hidden");
  if (scrollIntoView) {
    requestAnimationFrame(() => {
      card.scrollIntoView({ behavior: "auto", block: "end" });
    });
  }
}

function hideUnlockerCard() {
  $("#unlockerCard")?.classList.add("hidden");
}

function updateThreadLockBtn() {
  updateThreadNoticesBtn();
  const btn = $("#threadLockBtn");
  if (!btn) return;
  if (!STATE.active || STATE.active.provider !== "codex" || STATE.active.writable === false) {
    btn.classList.add("hidden");
    return;
  }
  btn.classList.remove("hidden");
  const isBlocked = !!(STATE.active.blockedInfo && STATE.active.blockedInfo.is_blocked);
  if (isBlocked) {
    btn.title = t("unlock_tip");
    btn.innerHTML = `<span class="insp-row-ico">${ico("unlock")}</span><span class="insp-row-lbl">${esc(t("unlock"))}</span><span class="insp-arrow" aria-hidden="true">${ico("chev-right")}</span>`;
  } else {
    btn.title = t("lock_tip");
    btn.innerHTML = `<span class="insp-row-ico">${ico("lock")}</span><span class="insp-row-lbl">${esc(t("lock"))}</span><span class="insp-arrow" aria-hidden="true">${ico("chev-right")}</span>`;
  }
}

$("#threadLockBtn").onclick = () => {
  if (!canMutateTranscript() || STATE.active.provider !== "codex") return;
  if (!guardNotRunning(STATE.active.provider)) return;
  if (STATE.active.blockedInfo && STATE.active.blockedInfo.is_blocked) {
    showUnlockerCard(STATE.active.blockedInfo, true);
  } else {
    openLockModal(STATE.active.provider, STATE.active.id);
  }
};

$("#unlockerDismissBtn").onclick = () => hideUnlockerCard();

$("#unlockerApplyBtn").onclick = async () => {
  if (!canMutateTranscript()) return;
  const { provider, id } = STATE.active;
  const context = { provider, cid: id };
  if (!guardNotRunning(provider)) return;
  if (!beginTranscriptMutation(context)) return;
  const btn = $("#unlockerApplyBtn");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("unlocking"))}</span>`;
  try {
    const r = await rpc("unlock_chat", provider, { cid: id });
    await waitJob(r.job_id);
    if (STATE.active?.provider === provider && STATE.active.id === id) hideUnlockerCard();
    toast(t("toast_unlocked"), "ok");
    await finishTranscriptMutation(context, true);
  } catch (e) {
    await finishTranscriptMutation(context, false);
    toast(e.message, "err");
  } finally {
    btn.disabled = false;
    btn.innerHTML = `${ico("unlock")}<span>${esc(t("yes"))}</span>`;
  }
};

let lockCtx = null;

function selectLockPreset(presetId) {
  const box = $("#lockPresets");
  $$(".preset-chip", box).forEach((b) => b.classList.toggle("active", b.dataset.preset === presetId));
  const reasonInput = $("#lockReasonInput");
  const codeInput = $("#lockCodeInput");
  if (presetId === "custom") {
    reasonInput.value = "";
    if (!codeInput.value.trim()) codeInput.value = "misalignmentPolicyViolation";
    reasonInput.focus();
    return;
  }
  const p = LOCK_PRESETS.find((x) => x.id === presetId);
  if (p) {
    reasonInput.value = p.message;
    codeInput.value = p.code;
  }
}

function openLockModal(provider, cid) {
  if (provider !== "codex") {
    toast(t("toast_codex_only"), "err");
    return;
  }
  lockCtx = { provider, cid };
  const box = $("#lockPresets");
  box.innerHTML =
    LOCK_PRESETS.map((p) => `<button type="button" class="preset-chip" data-preset="${esc(p.id)}">${esc(p.title)}</button>`).join("") +
    `<button type="button" class="preset-chip" data-preset="custom">${esc(t("custom_reason"))}</button>`;
  selectLockPreset(LOCK_PRESETS[0]?.id || "custom");
  openModal("lockModal");
}

$("#lockPresets").addEventListener("click", (ev) => {
  const chip = ev.target.closest(".preset-chip");
  if (!chip) return;
  selectLockPreset(chip.dataset.preset);
});

$("#lockReasonInput").addEventListener("input", () => {
  const val = $("#lockReasonInput").value;
  const matched = LOCK_PRESETS.find((p) => p.message === val);
  const id = matched ? matched.id : "custom";
  $$(".preset-chip", $("#lockPresets")).forEach((b) => b.classList.toggle("active", b.dataset.preset === id));
});

$("#lockApplyBtn").onclick = async () => {
  if (!lockCtx || lockCtx.pending) return;
  const context = lockCtx;
  const message = $("#lockReasonInput").value.trim();
  const code = $("#lockCodeInput").value.trim() || "misalignmentPolicyViolation";
  if (!message) {
    toast(t("toast_enter_reason"), "err");
    $("#lockReasonInput").focus();
    return;
  }
  if (!beginTranscriptMutation(context)) return;
  context.pending = true;
  const btn = $("#lockApplyBtn");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("locking"))}</span>`;
  try {
    const r = await rpc("lock_chat", context.provider, { cid: context.cid, message, code });
    await waitJob(r.job_id);
    context.pending = false;
    if (lockCtx === context) closeModal("lockModal", { force: true });
    toast(t("toast_locked"), "ok");
    await finishTranscriptMutation(context, true);
  } catch (e) {
    await finishTranscriptMutation(context, false);
    toast(e.message, "err");
  } finally {
    context.pending = false;
    if (lockCtx === context) {
      btn.disabled = false;
      btn.innerHTML = `${ico("lock")}<span>${esc(t("lock_apply"))}</span>`;
    }
  }
};

let noticeCtx = null;
let tasksCtx = null;
const TASKS_STATUS_ORDER = ["pending", "in_progress", "completed"];

function updateThreadNoticesBtn() {
  const context = STATE.active;
  const visible = context?.provider === "claude" && !context.readonlyBackup && context.writable !== false;
  const disabled = !visible || !canMutateTranscript(context) || isConvLocked(context.provider, context.id);
  const btn = $("#threadNoticesBtn");
  btn.classList.toggle("hidden", !visible);
  btn.disabled = disabled;
  const tasksBtn = $("#threadTasksBtn");
  if (tasksBtn) {
    tasksBtn.classList.toggle("hidden", !visible);
    tasksBtn.disabled = disabled;
  }
  updateThreadSelectBtn();
}

let msgSelectMode = false;
let msgSelectBusy = false;
let msgSelectLastKey = null;
const msgSelectedKeys = new Set();
const MSG_DEL_CIRCUMFERENCE = 2 * Math.PI * 17;

function canSelectMessages(context = STATE.active) {
  if (!context || context.readonlyBackup || context.writable === false) return false;
  return true;
}

function updateThreadSelectBtn() {
  const btn = $("#threadSelectBtn");
  if (!btn) return;
  const context = STATE.active;
  const visible = canSelectMessages(context);
  btn.classList.toggle("hidden", !visible);
  btn.disabled = !visible || msgSelectBusy || !canMutateTranscript(context) || isConvLocked(context.provider, context.id);
  btn.classList.toggle("active-toggle", msgSelectMode && visible);
  btn.setAttribute("aria-pressed", String(msgSelectMode && visible));
  if (!visible && msgSelectMode) exitMsgSelectMode();
}

let selectableKeyList = [];
const selectableKeyIndex = new Map();
let lastAllBtnChosen = null;

function popElement(el) {
  if (!el || document.documentElement?.dataset.motion === "reduced") return;
  if (typeof el.animate !== "function") return;
  el.animate(
    [
      { transform: "scale(0.8)" },
      { transform: "scale(1.16)", offset: 0.6 },
      { transform: "scale(1)" },
    ],
    { duration: 180, easing: "cubic-bezier(0.22, 1.4, 0.36, 1)" }
  );
}

function rebuildSelectableCache() {
  const feed = $("#chatFeed");
  selectableKeyList = [];
  selectableKeyIndex.clear();
  if (!feed) return;
  for (const el of feed.children) {
    const key = el.dataset?.key;
    const acts = el.__k1ttyItem?.actions;
    if (key && Array.isArray(acts) && acts.includes("del_single")) {
      selectableKeyIndex.set(key, selectableKeyList.length);
      selectableKeyList.push(key);
    }
  }
}

function selectableRows() {
  const rows = [];
  for (let i = 0; i < selectableKeyList.length; i++) {
    const row = feedRowMap.get(selectableKeyList[i]);
    if (row && row.isConnected) rows.push(row);
  }
  return rows;
}

function msgItemMatchesCat(it, cat) {
  if (!it) return false;
  if (cat === "thinking") return isThinkingItem(it);
  if (cat === "tools") return it.kind === "tool" && !isThinkingItem(it);
  if (cat === "errors") return it.kind === "error" || String(it.status || "").toLowerCase() === "error";
  return false;
}

let msgSelectDomDirty = false;

function syncMsgSelectFilters() {
  const wrap = $("#msgSelFilters");
  if (!wrap) return;
  if (!msgSelectMode || msgSelectBusy) {
    if (!wrap.classList.contains("hidden")) wrap.classList.add("hidden");
    return;
  }
  const totals = { tools: 0, thinking: 0, errors: 0 };
  const chosen = { tools: 0, thinking: 0, errors: 0 };
  for (let i = 0; i < selectableKeyList.length; i++) {
    const k = selectableKeyList[i];
    const it = feedRowMap.get(k)?.__k1ttyItem;
    if (!it) continue;
    const isSel = msgSelectedKeys.has(k);
    const isThink = isThinkingItem(it);
    if (isThink) {
      totals.thinking++;
      if (isSel) chosen.thinking++;
    } else if (it.kind === "tool") {
      totals.tools++;
      if (isSel) chosen.tools++;
    }
    if (it.kind === "error" || String(it.status || "").toLowerCase() === "error") {
      totals.errors++;
      if (isSel) chosen.errors++;
    }
  }
  const cats = ["tools", "thinking", "errors"];
  let anyCat = false;
  for (let i = 0; i < cats.length; i++) {
    const cat = cats[i];
    const btn = wrap.querySelector(`[data-sel-cat="${cat}"]`);
    if (!btn) continue;
    const total = totals[cat];
    if (total > 0) anyCat = true;
    btn.disabled = total === 0 || msgSelectBusy;
    btn.classList.toggle("active", total > 0 && chosen[cat] === total);
    const baseKey = cat === "tools" ? "msg_sel_cat_tools" : cat === "thinking" ? "msg_sel_cat_thinking" : "msg_sel_cat_errors";
    const nextText = total > 0 ? `${t(baseKey)} (${total})` : t(baseKey);
    if (btn.textContent !== nextText) btn.textContent = nextText;
  }
  wrap.classList.toggle("hidden", !anyCat);
}

$("#msgSelFilters")?.addEventListener("click", (ev) => {
  const btn = ev.target.closest("[data-sel-cat]");
  if (!btn || btn.disabled || !msgSelectMode || msgSelectBusy) return;
  const cat = btn.dataset.selCat;
  const matching = [];
  for (const k of selectableKeyList) {
    const el = feedRowMap.get(k);
    if (el && msgItemMatchesCat(el.__k1ttyItem, cat)) matching.push([k, el]);
  }
  if (!matching.length) return;
  const allChosen = matching.every(([k]) => msgSelectedKeys.has(k));
  for (const [k, el] of matching) {
    if (allChosen) msgSelectedKeys.delete(k);
    else msgSelectedKeys.add(k);
    el.classList.toggle("is-selected", !allChosen);
  }
  msgSelectLastKey = null;
  syncMsgSelectBar(true);
});

function syncMsgSelectBar(popBadge = false) {
  const bar = $("#msgSelectBar");
  const countEl = $("#msgSelCount");
  const delBtn = $("#msgSelDeleteBtn");
  const delLbl = $("#msgSelDeleteLabel");
  const clearBtn = $("#msgSelClearBtn");
  const allBtn = $("#msgSelAllBtn");
  if (!bar) return;
  const n = msgSelectedKeys.size;
  bar.classList.toggle("hidden", !msgSelectMode || msgSelectBusy);
  if (countEl) {
    countEl.textContent = String(n);
    if (popBadge) popElement(countEl);
  }
  if (clearBtn) clearBtn.disabled = n === 0 || msgSelectBusy;
  if (delBtn) {
    if (delBtn.classList.contains("armed")) disarmButton(delBtn);
    delBtn.disabled = n === 0 || msgSelectBusy;
  }
  if (delLbl) {
    delLbl.textContent = n > 0 ? t("msg_sel_delete", { n }) : t("delete");
  }
  if (allBtn) {
    const totalSelectable = selectableKeyList.length;
    const allChosen = totalSelectable > 0 && n === totalSelectable;
    allBtn.disabled = totalSelectable === 0 || msgSelectBusy;
    if (lastAllBtnChosen !== allChosen) {
      lastAllBtnChosen = allChosen;
      const span = allBtn.querySelector("span");
      const label = allChosen ? t("msg_sel_none") : t("msg_sel_all");
      if (span) span.textContent = label;
      else allBtn.innerHTML = `<span>${esc(label)}</span>`;
    }
  }
  syncMsgSelectFilters();
}

function syncMsgSelectDom() {
  if (!msgSelectMode && !msgSelectDomDirty) return;
  const feed = $("#chatFeed");
  const wrap = $("#chatWrap");
  if (!feed || !wrap) return;
  feed.classList.toggle("selecting", msgSelectMode);
  wrap.classList.toggle("msg-selecting", msgSelectMode);
  lastAllBtnChosen = null;
  if (!msgSelectMode) {
    msgSelectDomDirty = false;
    selectableKeyList = [];
    selectableKeyIndex.clear();
    for (const el of feed.children) {
      if (el.classList.contains("is-selectable") || el.classList.contains("is-selected")) {
        el.classList.remove("is-selectable", "is-selected");
      }
    }
    syncMsgSelectBar(false);
    return;
  }
  msgSelectDomDirty = true;
  selectableKeyList = [];
  selectableKeyIndex.clear();
  for (const el of feed.children) {
    const key = el.dataset?.key;
    const acts = el.__k1ttyItem?.actions;
    const ok = !!key && Array.isArray(acts) && acts.includes("del_single");
    el.classList.toggle("is-selectable", ok);
    if (ok) {
      selectableKeyIndex.set(key, selectableKeyList.length);
      selectableKeyList.push(key);
      el.classList.toggle("is-selected", msgSelectedKeys.has(key));
    } else if (el.classList.contains("is-selected")) {
      el.classList.remove("is-selected");
    }
  }
  for (const k of Array.from(msgSelectedKeys)) {
    if (!selectableKeyIndex.has(k)) msgSelectedKeys.delete(k);
  }
  syncMsgSelectBar(false);
}

function enterMsgSelectMode() {
  if (!canSelectMessages() || msgSelectBusy) return;
  msgSelectMode = true;
  msgSelectLastKey = null;
  msgSelectedKeys.clear();
  syncMsgSelectDom();
  updateThreadSelectBtn();
}

function exitMsgSelectMode() {
  if (typeof cancelMsgMarquee === "function") cancelMsgMarquee();
  if (!msgSelectMode && msgSelectedKeys.size === 0 && !msgSelectDomDirty) return;
  msgSelectMode = false;
  msgSelectDomDirty = false;
  msgSelectLastKey = null;
  msgSelectedKeys.clear();
  selectableKeyList = [];
  selectableKeyIndex.clear();
  lastAllBtnChosen = null;
  const feed = $("#chatFeed");
  const wrap = $("#chatWrap");
  feed?.classList.remove("selecting");
  wrap?.classList.remove("msg-selecting");
  if (feed) {
    for (const el of feed.children) {
      if (el.classList.contains("is-selectable") || el.classList.contains("is-selected")) {
        el.classList.remove("is-selectable", "is-selected");
      }
    }
  }
  const delBtn = $("#msgSelDeleteBtn");
  if (delBtn?.classList.contains("armed")) disarmButton(delBtn);
  $("#msgSelectBar")?.classList.add("hidden");
  updateThreadSelectBtn();
}

function toggleMsgSelection(key, shiftKey = false) {
  if (!msgSelectMode || msgSelectBusy || !key) return;
  if (!selectableKeyIndex.has(key)) {
    rebuildSelectableCache();
    if (!selectableKeyIndex.has(key)) return;
  }
  const targetRow = feedRowMap.get(key);
  if (!targetRow || !targetRow.isConnected) return;
  const willSelect = !msgSelectedKeys.has(key);
  if (shiftKey && msgSelectLastKey && msgSelectLastKey !== key) {
    const i1 = selectableKeyIndex.get(msgSelectLastKey);
    const i2 = selectableKeyIndex.get(key);
    if (i1 !== undefined && i2 !== undefined) {
      const lo = Math.min(i1, i2);
      const hi = Math.max(i1, i2);
      for (let i = lo; i <= hi; i++) {
        const rk = selectableKeyList[i];
        if (willSelect) msgSelectedKeys.add(rk);
        else msgSelectedKeys.delete(rk);
        feedRowMap.get(rk)?.classList.toggle("is-selected", willSelect);
      }
      msgSelectLastKey = key;
      syncMsgSelectBar(true);
      return;
    }
  }
  if (willSelect) msgSelectedKeys.add(key);
  else msgSelectedKeys.delete(key);
  targetRow.classList.toggle("is-selected", willSelect);
  msgSelectLastKey = key;
  syncMsgSelectBar(true);
}

function updateDelStage({ done, total, phase, title, busy = false, completed = false, pop = false }) {
  const stage = $("#msgDelStage");
  const ringFill = $("#msgDelRingFill");
  const ringNum = $("#msgDelRingNum");
  const titleEl = $("#msgDelTitle");
  const phaseEl = $("#msgDelPhase");
  const subEl = $("#msgDelSub");
  const railFill = $("#msgDelRailFill");
  if (!stage) return;
  stage.classList.remove("hidden", "is-leaving");
  stage.classList.toggle("is-busy", busy);
  stage.classList.toggle("is-done", completed);
  const pct = total > 0 ? Math.min(1, Math.max(0, done / total)) : 0;
  if (ringFill && !busy) {
    ringFill.style.strokeDashoffset = String(MSG_DEL_CIRCUMFERENCE * (1 - pct));
  }
  if (railFill) {
    if (busy) {
      railFill.style.transform = "";
    } else {
      railFill.style.transform = `scaleX(${completed ? 1 : pct})`;
    }
  }
  if (ringNum) {
    ringNum.textContent = String(done);
    if (pop) popElement(ringNum);
  }
  if (titleEl) {
    titleEl.textContent = busy && done === 0
      ? t("msg_del_preparing", { n: total })
      : t("msg_del_progress", { done, total });
  }
  if (phaseEl) phaseEl.textContent = phase || "";
  if (subEl) subEl.textContent = title ? t("msg_del_in_chat", { title }) : "";
}

function hideDelStage() {
  const stage = $("#msgDelStage");
  const wrap = $("#chatWrap");
  wrap?.classList.remove("msg-deleting");
  if (!stage || stage.classList.contains("hidden")) return;
  stage.classList.add("is-leaving");
  setTimeout(() => {
    stage.classList.add("hidden");
    stage.classList.remove("is-leaving", "is-busy", "is-done");
  }, 220);
}

async function executeDeleteBatch() {
  if (!canMutateTranscript() || msgSelectBusy || msgSelectedKeys.size === 0) return;
  const active = STATE.active;
  if (!active || !guardNotRunning(active.provider)) return;
  const { provider, id } = active;
  if (!selectableKeyList.length) rebuildSelectableCache();
  const orderedRows = selectableRows().filter((r) => msgSelectedKeys.has(r.dataset.key));
  const keys = orderedRows.map((r) => r.dataset.key);
  if (!keys.length) return;
  const context = { provider, cid: id };
  if (!beginTranscriptMutation(context)) return;

  const reduced = document.documentElement?.dataset.motion === "reduced";
  const conv = findConvByKey(provider, id);
  const rawTitle = conv?.title || $("#threadTitle")?.textContent || id;
  const displayTitle = PRIVACY_ON ? "•••" : rawTitle;
  const total = keys.length;

  msgSelectBusy = true;
  $("#chatWrap")?.classList.add("msg-deleting");
  $("#msgSelectBar")?.classList.add("hidden");
  updateThreadSelectBtn();
  for (const row of orderedRows) {
    row.classList.add("is-deleting-queued");
  }
  updateDelStage({
    done: 0,
    total,
    phase: t("msg_del_phase_backup"),
    title: displayTitle,
    busy: true,
    completed: false,
  });

  try {
    const r = await rpc("delete_batch", provider, { cid: id, keys, confirm: true });
    updateDelStage({
      done: 0,
      total,
      phase: t("msg_del_phase_write"),
      title: displayTitle,
      busy: true,
      completed: false,
    });
    const res = await waitJob(r.job_id);
    const jobRes = res?.result || res || {};
    const deletedCount = Number(jobRes.deleted_count) || total;
    const backupDir = jobRes.backup || null;

    const stillHere = STATE.active?.provider === provider && STATE.active.id === id && !STATE.active.readonlyBackup;
    if (stillHere && !reduced) {
      const scroll = $("#feedScroll");
      const scRect = scroll ? scroll.getBoundingClientRect() : null;
      const visibleRows = [];
      const offscreenRows = [];
      for (let i = 0; i < orderedRows.length; i++) {
        const row = orderedRows[i];
        if (!row.isConnected) continue;
        if (scRect) {
          const rect = row.getBoundingClientRect();
          if (rect.bottom >= scRect.top - 120 && rect.top <= scRect.bottom + 120) {
            visibleRows.push(row);
          } else {
            offscreenRows.push(row);
          }
        } else {
          visibleRows.push(row);
        }
      }
      for (let i = 0; i < offscreenRows.length; i++) {
        offscreenRows[i].classList.remove("is-deleting-queued", "is-selected");
      }
      const animRows = visibleRows.length ? visibleRows : orderedRows.slice(0, Math.min(8, orderedRows.length));
      const steps = Math.max(1, animRows.length);
      const stagger = steps <= 8 ? 65 : steps <= 20 ? 38 : Math.max(16, Math.floor(720 / steps));
      for (let i = 0; i < animRows.length; i++) {
        const row = animRows[i];
        const doneStep = Math.min(deletedCount, Math.max(1, Math.round(((i + 1) / steps) * deletedCount)));
        updateDelStage({
          done: doneStep,
          total: deletedCount,
          phase: t("msg_del_phase_removing"),
          title: displayTitle,
          busy: false,
          completed: false,
          pop: true,
        });
        if (row.isConnected) {
          row.classList.remove("is-deleting-queued", "is-selected");
          row.classList.add("is-deleting-out");
        }
        if (i + 1 < animRows.length) {
          await new Promise((resolve) => setTimeout(resolve, stagger));
        }
      }
      await new Promise((resolve) => setTimeout(resolve, 200));
      const anchor = captureTranscriptAnchor();
      for (const row of orderedRows) {
        if (row.dataset?.key) feedRowMap.delete(row.dataset.key);
        row.remove();
      }
      restoreTranscriptAnchor(anchor);
      feedScrollbar?.update();
    } else if (stillHere) {
      const anchor = captureTranscriptAnchor();
      for (const row of orderedRows) {
        if (row.dataset?.key) feedRowMap.delete(row.dataset.key);
        row.remove();
      }
      restoreTranscriptAnchor(anchor);
      feedScrollbar?.update();
    }

    updateDelStage({
      done: deletedCount,
      total: deletedCount,
      phase: t("msg_del_phase_done"),
      title: displayTitle,
      busy: false,
      completed: true,
      pop: true,
    });

    msgSelectBusy = false;
    exitMsgSelectMode();
    await finishTranscriptMutation(context, true);
    scheduleBackgroundRefresh();

    setTimeout(() => {
      hideDelStage();
      if (backupDir) {
        setTimeout(() => {
          toast(
            t("toast_batch_deleted", { n: deletedCount }),
            "ok",
            {
              label: t("toast_undo"),
              onClick: async () => {
                try {
                  const rr = await rpc("restore", provider, { backup_dir: backupDir, confirm: true });
                  await waitJob(rr.job_id);
                  toast(t("toast_restored"), "ok");
                  const pRefresh = refreshAll(true);
                  if (STATE.active?.provider === provider && STATE.active.id === id) {
                    await openThread(provider, id, { preserveSys: true });
                  }
                  pRefresh.catch(() => {});
                } catch (e) {
                  toast(e.message, "err");
                }
              },
            }
          );
        }, 240);
      }
    }, reduced ? 350 : 1050);
  } catch (e) {
    for (const row of orderedRows) {
      row.classList.remove("is-deleting-queued");
    }
    msgSelectBusy = false;
    hideDelStage();
    syncMsgSelectBar(false);
    updateThreadSelectBtn();
    await finishTranscriptMutation(context, false);
    toast(e.message, "err");
  }
}

$("#threadSelectBtn")?.addEventListener("click", () => {
  if (msgSelectMode) exitMsgSelectMode();
  else enterMsgSelectMode();
});
$("#msgSelCloseBtn")?.addEventListener("click", () => exitMsgSelectMode());
$("#msgSelClearBtn")?.addEventListener("click", () => {
  for (const k of msgSelectedKeys) {
    feedRowMap.get(k)?.classList.remove("is-selected");
  }
  msgSelectedKeys.clear();
  msgSelectLastKey = null;
  syncMsgSelectBar(false);
});
$("#msgSelAllBtn")?.addEventListener("click", () => {
  if (!selectableKeyList.length) rebuildSelectableCache();
  if (!selectableKeyList.length) return;
  const allChosen = msgSelectedKeys.size === selectableKeyList.length;
  for (let i = 0; i < selectableKeyList.length; i++) {
    const k = selectableKeyList[i];
    if (allChosen) msgSelectedKeys.delete(k);
    else msgSelectedKeys.add(k);
    feedRowMap.get(k)?.classList.toggle("is-selected", !allChosen);
  }
  msgSelectLastKey = null;
  syncMsgSelectBar(true);
});
$("#msgSelDeleteBtn")?.addEventListener("click", () => {
  const btn = $("#msgSelDeleteBtn");
  if (!btn || btn.disabled || msgSelectedKeys.size === 0) return;
  if (!STATE.active || !guardNotRunning(STATE.active.provider)) return;
  handleArmedClick(btn, t("msg_sel_confirm", { n: msgSelectedKeys.size }), () => executeDeleteBatch());
});
let marqueeActive = false;
let suppressFeedClick = false;
let suppressFeedClickTimer = 0;
let marqueePending = false;
let marqueePointerId = null;
let marqueeStartX = 0;
let marqueeStartY = 0;
let marqueeCurX = 0;
let marqueeCurY = 0;
let marqueeAnchorContentX = 0;
let marqueeAnchorContentY = 0;
let marqueeAnchorRow = null;
let marqueeAnchorRowRelY = 0;
let marqueeDirty = false;
let marqueeRaf = 0;
let marqueeBaseSet = null;
let marqueePrevKeys = null;

function stopMarqueeListeners() {
  window.removeEventListener("pointermove", onMarqueePointerMove);
  window.removeEventListener("pointerup", onMarqueePointerUp);
  window.removeEventListener("pointercancel", onMarqueePointerCancel);
  window.removeEventListener("blur", onMarqueeBlur);
  feedScrollEl?.removeEventListener("scroll", onMarqueeScroll);
}

function updateMarqueeVisualAndSelection(scrollRect) {
  const scroll = feedScrollEl;
  const feed = $("#chatFeed");
  const wrap = $("#chatWrap");
  const box = $("#msgMarquee");
  if (!scroll || !feed || !wrap || !box) return;

  const anchorY = marqueeAnchorRow && marqueeAnchorRow.isConnected
    ? (marqueeAnchorRow.getBoundingClientRect().top - scrollRect.top + scroll.scrollTop + marqueeAnchorRowRelY)
    : marqueeAnchorContentY;
  const curContentX = marqueeCurX - scrollRect.left + scroll.scrollLeft;
  const curContentY = marqueeCurY - scrollRect.top + scroll.scrollTop;
  const minX = Math.min(marqueeAnchorContentX, curContentX);
  const maxX = Math.max(marqueeAnchorContentX, curContentX);
  const minY = Math.min(anchorY, curContentY);
  const maxY = Math.max(anchorY, curContentY);

  const wrapRect = wrap.getBoundingClientRect();
  const vx1 = Math.max(0, Math.min(scroll.clientWidth, minX - scroll.scrollLeft));
  const vx2 = Math.max(0, Math.min(scroll.clientWidth, maxX - scroll.scrollLeft));
  const vy1 = Math.max(0, Math.min(scroll.clientHeight, minY - scroll.scrollTop));
  const vy2 = Math.max(0, Math.min(scroll.clientHeight, maxY - scroll.scrollTop));
  const left = Math.round(scrollRect.left - wrapRect.left + vx1);
  const top = Math.round(scrollRect.top - wrapRect.top + vy1);
  const width = Math.max(0, Math.round(vx2 - vx1));
  const height = Math.max(0, Math.round(vy2 - vy1));

  const nextInBox = new Set();
  const totalSelectable = selectableKeyList.length;
  if (totalSelectable > 0 && maxY > minY) {
    const feedRect = feed.getBoundingClientRect();
    const feedLeft = feedRect.left - scrollRect.left + scroll.scrollLeft;
    const feedRight = feedRect.right - scrollRect.left + scroll.scrollLeft;
    if (maxX > feedLeft && minX < feedRight) {
      const boundsCache = new Map();
      const boundsAt = (idx) => {
        let b = boundsCache.get(idx);
        if (b !== undefined) return b;
        const row = feedRowMap.get(selectableKeyList[idx]);
        if (!row || !row.isConnected) {
          b = { top: -1e9, bottom: -1e9 };
        } else {
          const r = row.getBoundingClientRect();
          b = {
            top: r.top - scrollRect.top + scroll.scrollTop,
            bottom: r.bottom - scrollRect.top + scroll.scrollTop,
          };
        }
        boundsCache.set(idx, b);
        return b;
      };
      let lo = 0;
      let hi = totalSelectable;
      while (lo < hi) {
        const mid = (lo + hi) >>> 1;
        if (boundsAt(mid).bottom <= minY) lo = mid + 1;
        else hi = mid;
      }
      const firstIdx = lo;
      let lo2 = firstIdx;
      let hi2 = totalSelectable;
      while (lo2 < hi2) {
        const mid = (lo2 + hi2) >>> 1;
        if (boundsAt(mid).top < maxY) lo2 = mid + 1;
        else hi2 = mid;
      }
      for (let i = firstIdx; i < lo2; i++) {
        nextInBox.add(selectableKeyList[i]);
      }
    }
  }

  box.style.transform = `translate3d(${left}px, ${top}px, 0)`;
  box.style.width = `${width}px`;
  box.style.height = `${height}px`;

  const prevKeys = marqueePrevKeys || new Set();
  const baseSet = marqueeBaseSet || new Set();
  const prevSize = msgSelectedKeys.size;
  for (const k of nextInBox) {
    if (!prevKeys.has(k) && !msgSelectedKeys.has(k)) {
      msgSelectedKeys.add(k);
      feedRowMap.get(k)?.classList.add("is-selected");
    }
  }
  for (const k of prevKeys) {
    if (!nextInBox.has(k) && !baseSet.has(k)) {
      msgSelectedKeys.delete(k);
      feedRowMap.get(k)?.classList.remove("is-selected");
    }
  }
  marqueePrevKeys = nextInBox;
  if (msgSelectedKeys.size !== prevSize) {
    syncMsgSelectBar(false);
  }
}

function marqueeTick() {
  marqueeRaf = 0;
  if (!marqueeActive) return;
  const scroll = feedScrollEl;
  if (!scroll || !msgSelectMode || msgSelectBusy) {
    cancelMsgMarquee();
    return;
  }
  const scrollRect = scroll.getBoundingClientRect();
  let scrolled = false;
  const topZone = scrollRect.top + 56;
  const botZone = scrollRect.bottom - 76;
  if (marqueeCurY < topZone && scroll.scrollTop > 0) {
    const speed = Math.min(26, Math.max(4, Math.round((topZone - marqueeCurY) * 0.45)));
    const nextTop = Math.max(0, scroll.scrollTop - speed);
    if (nextTop !== scroll.scrollTop) {
      scroll.scrollTop = nextTop;
      scrolled = true;
    }
  } else if (marqueeCurY > botZone) {
    const maxScroll = Math.max(0, scroll.scrollHeight - scroll.clientHeight);
    if (scroll.scrollTop < maxScroll) {
      const speed = Math.min(26, Math.max(4, Math.round((marqueeCurY - botZone) * 0.45)));
      const nextTop = Math.min(maxScroll, scroll.scrollTop + speed);
      if (nextTop !== scroll.scrollTop) {
        scroll.scrollTop = nextTop;
        scrolled = true;
      }
    }
  }
  if (marqueeDirty || scrolled) {
    marqueeDirty = false;
    updateMarqueeVisualAndSelection(scrollRect);
  }
  if (scrolled) {
    marqueeRaf = requestAnimationFrame(marqueeTick);
  }
}

function onMarqueeScroll() {
  if (!marqueeActive) return;
  marqueeDirty = true;
  if (!marqueeRaf) marqueeRaf = requestAnimationFrame(marqueeTick);
}

function onMarqueePointerMove(ev) {
  if (!marqueePending && !marqueeActive) return;
  if (marqueePointerId !== null && ev.pointerId !== marqueePointerId) return;
  marqueeCurX = ev.clientX;
  marqueeCurY = ev.clientY;
  if (!marqueeActive) {
    const dx = ev.clientX - marqueeStartX;
    const dy = ev.clientY - marqueeStartY;
    if (dx * dx + dy * dy < 36) return;
    marqueeActive = true;
    marqueePending = false;
    suppressFeedClick = true;
    if (suppressFeedClickTimer) {
      clearTimeout(suppressFeedClickTimer);
      suppressFeedClickTimer = 0;
    }
    window.getSelection?.()?.removeAllRanges?.();
    cancelBottomSettle();
    if (!selectableKeyList.length) rebuildSelectableCache();
    marqueeBaseSet = new Set(msgSelectedKeys);
    marqueePrevKeys = new Set();
    $("#chatWrap")?.classList.add("msg-marquee-active");
    $("#msgMarquee")?.classList.remove("hidden");
    marqueeDirty = true;
    if (!marqueeRaf) marqueeRaf = requestAnimationFrame(marqueeTick);
  } else {
    marqueeDirty = true;
    if (!marqueeRaf) marqueeRaf = requestAnimationFrame(marqueeTick);
  }
}

function finishMsgMarquee(revert = false) {
  const wasActive = marqueeActive;
  marqueePending = false;
  marqueeActive = false;
  marqueePointerId = null;
  marqueeDirty = false;
  if (marqueeRaf) {
    cancelAnimationFrame(marqueeRaf);
    marqueeRaf = 0;
  }
  stopMarqueeListeners();
  $("#chatWrap")?.classList.remove("msg-marquee-active");
  const box = $("#msgMarquee");
  if (box) {
    box.classList.add("hidden");
    box.style.width = "0px";
    box.style.height = "0px";
  }
  if (wasActive && revert && marqueeBaseSet && marqueePrevKeys) {
    const prevSize = msgSelectedKeys.size;
    for (const k of marqueePrevKeys) {
      if (!marqueeBaseSet.has(k)) {
        msgSelectedKeys.delete(k);
        feedRowMap.get(k)?.classList.remove("is-selected");
      }
    }
    if (msgSelectedKeys.size !== prevSize) syncMsgSelectBar(false);
  } else if (wasActive && marqueePrevKeys && marqueePrevKeys.size > 0) {
    let lastKey = null;
    for (const k of marqueePrevKeys) lastKey = k;
    if (lastKey) msgSelectLastKey = lastKey;
  }
  marqueeAnchorRow = null;
  marqueeBaseSet = null;
  marqueePrevKeys = null;
  if (wasActive) {
    suppressFeedClick = true;
    if (suppressFeedClickTimer) clearTimeout(suppressFeedClickTimer);
    suppressFeedClickTimer = setTimeout(() => {
      suppressFeedClickTimer = 0;
      suppressFeedClick = false;
    }, 0);
  }
}

function cancelMsgMarquee(revert = false) {
  if (!marqueePending && !marqueeActive) return;
  finishMsgMarquee(revert);
}

function onMarqueePointerUp(ev) {
  if (marqueePointerId !== null && ev.pointerId !== marqueePointerId) return;
  finishMsgMarquee(false);
}

function onMarqueePointerCancel(ev) {
  if (marqueePointerId !== null && ev.pointerId !== marqueePointerId) return;
  finishMsgMarquee(false);
}

function onMarqueeBlur() {
  finishMsgMarquee(false);
}

feedScrollEl?.addEventListener("pointerdown", (ev) => {
  if (!msgSelectMode || msgSelectBusy || ev.button !== 0) return;
  if (ev.target.closest("button, a, input, textarea, .msg-actions, .md-expand-bar, .clamp-bar, .lg-sb-track, .overlay-sb")) return;
  const scroll = feedScrollEl;
  const scrollRect = scroll.getBoundingClientRect();
  marqueePending = true;
  marqueeActive = false;
  marqueePointerId = ev.pointerId;
  marqueeStartX = ev.clientX;
  marqueeStartY = ev.clientY;
  marqueeCurX = ev.clientX;
  marqueeCurY = ev.clientY;
  marqueeAnchorContentX = ev.clientX - scrollRect.left + scroll.scrollLeft;
  marqueeAnchorContentY = ev.clientY - scrollRect.top + scroll.scrollTop;
  const hitRow = ev.target.closest?.(".msg-block, .tool-block, .notice-block");
  if (hitRow && hitRow.isConnected) {
    marqueeAnchorRow = hitRow;
    marqueeAnchorRowRelY = ev.clientY - hitRow.getBoundingClientRect().top;
  } else {
    marqueeAnchorRow = null;
    marqueeAnchorRowRelY = 0;
  }
  window.addEventListener("pointermove", onMarqueePointerMove, { passive: true });
  window.addEventListener("pointerup", onMarqueePointerUp, { passive: true });
  window.addEventListener("pointercancel", onMarqueePointerCancel, { passive: true });
  window.addEventListener("blur", onMarqueeBlur);
  scroll.addEventListener("scroll", onMarqueeScroll, { passive: true });
});

$("#chatFeed")?.addEventListener("click", (ev) => {
  if (!msgSelectMode || msgSelectBusy) return;
  if (suppressFeedClick) {
    suppressFeedClick = false;
    if (suppressFeedClickTimer) {
      clearTimeout(suppressFeedClickTimer);
      suppressFeedClickTimer = 0;
    }
    ev.preventDefault();
    ev.stopPropagation();
    return;
  }
  if (ev.target.closest("button, a, .msg-actions, .md-expand-bar, .clamp-bar")) return;
  const block = ev.target.closest(".msg-block, .tool-block, .notice-block");
  if (!block || !block.classList.contains("is-selectable")) return;
  ev.preventDefault();
  ev.stopPropagation();
  toggleMsgSelection(block.dataset.key, ev.shiftKey);
}, true);

function showNoticeError(error) {
  const raw = error ? String(error.message || error) : "";
  const message = localizeBackendText(raw);
  $("#noticeError").textContent = message;
  $("#noticeError").classList.toggle("hidden", !message);
  $("#noticeReloadBtn").classList.toggle("hidden", !message);
}

function syncNoticeControls() {
  const context = noticeCtx;
  if (!context) return;
  const ready = context.ready && context.writable && !context.pending;
  const chosen = context.types.find((type) => type.id === context.type);
  const hasText = !!$("#noticeTextInput").value.trim() || context.type === "safety_classifier";
  const apply = $("#noticeApplyBtn");
  apply.disabled = !ready || !chosen || !hasText;
  apply.setAttribute("aria-busy", String(context.pending));
  const btnStateKey = `${context.pending ? 1 : 0}|${context.action || ""}|${CUR_LANG}`;
  if (apply.dataset.btnState !== btnStateKey) {
    apply.dataset.btnState = btnStateKey;
    apply.innerHTML = context.pending && context.action === "add_system_notice"
      ? `${ico("loader", "spin")}<span>${esc(t("notices_adding"))}</span>`
      : `${ico("plus")}<span>${esc(t("notices_add"))}</span>`;
  }
  const remove = $("#noticeDeleteBtn");
  remove.disabled = !ready || !context.count;
  if (!ARMED.has(remove)) {
    if (remove.dataset.btnState !== btnStateKey) {
      remove.dataset.btnState = btnStateKey;
      remove.innerHTML = context.pending && context.action === "delete_system_notices"
        ? `${ico("loader", "spin")}<span>${esc(t("deleting"))}</span>`
        : `${ico("trash")}<span class="arm-label">${esc(t("notices_delete_all"))}</span><span class="arm-bar"></span>`;
    }
  } else {
    delete remove.dataset.btnState;
  }
  $("#noticeTextInput").disabled = context.pending;
  $("#noticeReloadBtn").disabled = context.pending || context.reading;
  const loadTxt = context.reading ? t("notices_loading") : "";
  if ($("#noticeLoadState").textContent !== loadTxt) $("#noticeLoadState").textContent = loadTxt;
  const sumTxt = context.ready ? context.count ? t("notices_count", { n: context.count }) : t("notices_none") : "";
  if ($("#noticeSummary").textContent !== sumTxt) $("#noticeSummary").textContent = sumTxt;
  const prefix = chosen?.prefix || "";
  if ($("#noticePrefix").textContent !== prefix) $("#noticePrefix").textContent = prefix;
  $("#noticePrefix").classList.toggle("hidden", !prefix);
  const lblTxt = t(prefix ? "notices_extra" : "notices_text");
  if ($("#noticeTextLabel").textContent !== lblTxt) $("#noticeTextLabel").textContent = lblTxt;
  const phTxt = t(prefix ? "notices_extra_ph" : "notices_text_ph");
  if ($("#noticeTextInput").placeholder !== phTxt) $("#noticeTextInput").placeholder = phTxt;
  const radioKey = `${ready ? 1 : 0}|${context.type || ""}|${context.types.length}`;
  if (context._radioKey !== radioKey) {
    context._radioKey = radioKey;
    for (const button of $$("[data-notice-type]", $("#noticeTypeOptions"))) {
      const selected = button.dataset.noticeType === context.type;
      button.setAttribute("aria-checked", String(selected));
      button.tabIndex = selected ? 0 : -1;
      button.disabled = !ready;
    }
  }
}

function renderNoticeState() {
  if (!noticeCtx) return;
  noticeCtx._radioKey = "";
  $("#noticeTypeOptions").innerHTML = noticeCtx.types.map((type) => {
    const key = "notices_" + type.id;
    const label = I18N[CUR_LANG][key] ? t(key) : type.label || type.id;
    const icon = type.id === "safety_classifier" ? "shield" : type.id === "warning" ? "warn" : "info";
    return `<button type="button" class="notice-type" role="radio" data-notice-type="${esc(type.id)}" aria-checked="false" tabindex="-1">${ico(icon)}<span>${esc(label)}</span></button>`;
  }).join("");
  syncNoticeControls();
}

async function loadNoticeInfo(context) {
  if (noticeCtx !== context || context.reading || context.pending) return;
  const request = ++context.request;
  context.reading = true;
  context.ready = false;
  syncNoticeControls();
  try {
    const info = await rpc("system_notices_info", context.provider, { cid: context.cid });
    if (noticeCtx !== context || context.request !== request || !$("#noticeModal").classList.contains("open")) return;
    context.revision = info.revision;
    context.types = Array.isArray(info.types) ? info.types : [];
    context.count = Number(info.notice_count) || 0;
    context.writable = info.writable !== false;
    context.ready = !!info.revision;
    if (!context.writable) showNoticeError(info.lock_reason || t("status_ro"));
    if (!context.types.some((type) => type.id === context.type)) {
      context.type = context.types.find((type) => type.id === "notice")?.id || context.types[0]?.id;
    }
    renderNoticeState();
  } catch (error) {
    if (noticeCtx === context && context.request === request) showNoticeError(error);
  } finally {
    context.reading = false;
    if (noticeCtx === context && context.request === request) syncNoticeControls();
  }
}

async function openNoticeModal(provider, cid) {
  if (provider !== "claude" || transcriptMutationPending({ provider, cid })) return;
  if (STATE.active?.provider === provider && STATE.active.id === cid
      && (STATE.active.readonlyBackup || STATE.active.writable === false || !canMutateTranscript())) return;
  const conv = findConvByKey(provider, cid);
  if (conv?.writable === false || !guardNotRunning(provider)) return;
  const context = noticeCtx = { provider, cid, ready: false, pending: false, reading: false, request: 0,
    revision: null, types: [], type: "notice", count: 0, writable: false };
  $("#noticeChatTitle").textContent = conv?.title || cid;
  $("#noticeTextInput").value = "";
  showNoticeError(null);
  disarmButton($("#noticeDeleteBtn"));
  renderNoticeState();
  openModal("noticeModal");
  await loadNoticeInfo(context);
  if (noticeCtx === context && context.ready && $("#noticeModal").classList.contains("open")) {
    $("#noticeTextInput").focus({ preventScroll: true });
  }
}

async function executeNoticeChange(context, action, data = {}) {
  if (noticeCtx !== context || !context.ready || !context.writable || context.pending) return;
  if (!guardNotRunning(context.provider) || !beginTranscriptMutation(context)) return;
  context.pending = true;
  context.action = action;
  disarmButton($("#noticeDeleteBtn"));
  showNoticeError(null);
  syncNoticeControls();
  updateThreadNoticesBtn();
  let changed = false;
  try {
    const result = await rpc(action, context.provider, { cid: context.cid, revision: context.revision, confirm: true, ...data });
    const job = await waitJob(result.job_id);
    changed = job.result?.changed !== false;
    context.ready = false;
    context.pending = false;
    if (noticeCtx === context) closeModal("noticeModal", { force: true });
    await finishTranscriptMutation(context, changed);
    toast(action === "add_system_notice" ? t("notices_added") : t("notices_deleted", { n: job.result?.deleted_count || 0 }), "ok");
    scheduleBackgroundRefresh();
  } catch (error) {
    await finishTranscriptMutation(context, changed);
    if (noticeCtx === context) {
      showNoticeError(error);
      context.pending = false;
      await loadNoticeInfo(context);
    } else {
      toast(error.message || String(error), "err");
    }
  } finally {
    context.pending = false;
    if (noticeCtx === context) syncNoticeControls();
    updateThreadNoticesBtn();
  }
}

async function applySystemNotice() {
  const context = noticeCtx;
  if (!context?.ready || context.pending || !context.types.some((type) => type.id === context.type)) return;
  const text = $("#noticeTextInput").value;
  if (!text.trim() && context.type !== "safety_classifier") {
    showNoticeError(t("notices_enter_text"));
    $("#noticeTextInput").focus();
    return;
  }
  await executeNoticeChange(context, "add_system_notice", { notice_type: context.type, text });
}

async function deleteSystemNotices() {
  const context = noticeCtx;
  if (!context?.ready || !context.count || context.pending) return;
  await executeNoticeChange(context, "delete_system_notices");
}

$("#threadNoticesBtn").onclick = () => {
  if (STATE.active) openNoticeModal(STATE.active.provider, STATE.active.id);
};
$("#noticeApplyBtn").onclick = applySystemNotice;
$("#noticeDeleteBtn").onclick = () => {
  if (noticeCtx?.ready && !noticeCtx.pending && noticeCtx.count) {
    handleArmedClick($("#noticeDeleteBtn"), t("confirm_delete"), deleteSystemNotices);
  }
};
$("#noticeReloadBtn").onclick = () => {
  if (!noticeCtx || noticeCtx.pending || noticeCtx.reading) return;
  showNoticeError(null);
  loadNoticeInfo(noticeCtx);
};
$("#noticeTextInput").addEventListener("input", syncNoticeControls);
$("#noticeTypeOptions").addEventListener("click", (event) => {
  const button = event.target.closest("[data-notice-type]");
  if (!button || button.disabled || !noticeCtx || noticeCtx.pending) return;
  noticeCtx.type = button.dataset.noticeType;
  syncNoticeControls();
});
$("#noticeTypeOptions").addEventListener("keydown", (event) => {
  const buttons = $$("[data-notice-type]:not(:disabled)", $("#noticeTypeOptions"));
  const current = buttons.indexOf(event.target.closest("[data-notice-type]"));
  if (current < 0 || !["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
  event.preventDefault();
  const next = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1
    : (current + (["ArrowLeft", "ArrowUp"].includes(event.key) ? -1 : 1) + buttons.length) % buttons.length;
  buttons[next].click();
  buttons[next].focus();
});

function normalizeTaskStatus(status) {
  return TASKS_STATUS_ORDER.includes(status) ? status : "pending";
}

function nextTaskStatus(status) {
  const idx = TASKS_STATUS_ORDER.indexOf(normalizeTaskStatus(status));
  return TASKS_STATUS_ORDER[(idx + 1) % TASKS_STATUS_ORDER.length];
}

function taskStatusLabel(status) {
  const st = normalizeTaskStatus(status);
  if (st === "completed") return t("tasks_status_completed");
  if (st === "in_progress") return t("tasks_status_in_progress");
  return t("tasks_status_pending");
}

function parsePastedTaskLines(text) {
  const rawLines = String(text || "").split(/\r?\n/);
  const parsed = [];
  for (const raw of rawLines) {
    let line = raw.trim();
    if (!line) continue;
    let status = "pending";
    const cbMatch = line.match(/^[-*+]\s*\[([ xX\-~])\]\s*(.*)$/);
    if (cbMatch) {
      const mark = cbMatch[1];
      if (mark === "x" || mark === "X") status = "completed";
      else if (mark === "-" || mark === "~") status = "in_progress";
      line = cbMatch[2].trim();
    } else {
      const bareCbMatch = line.match(/^\[([ xX\-~])\]\s*(.*)$/);
      if (bareCbMatch) {
        const mark = bareCbMatch[1];
        if (mark === "x" || mark === "X") status = "completed";
        else if (mark === "-" || mark === "~") status = "in_progress";
        line = bareCbMatch[2].trim();
      } else {
        line = line.replace(/^(?:[-*+]|\d+[.)])\s+/, "").trim();
      }
    }
    if (!line) continue;
    parsed.push({ content: line, status });
  }
  return parsed;
}

function showTasksError(error) {
  const errEl = $("#tasksError");
  const reloadBtn = $("#tasksReloadBtn");
  const raw = error ? String(error.message || error) : "";
  const message = localizeBackendText(raw);
  if (errEl) {
    errEl.textContent = message;
    errEl.classList.toggle("hidden", !message);
  }
  if (reloadBtn) reloadBtn.classList.toggle("hidden", !message);
}

function syncTasksProgress() {
  const ctx = tasksCtx;
  const items = ctx ? ctx.items : [];
  const total = items.length;
  let done = 0;
  let active = 0;
  for (const item of items) {
    if (item.status === "completed") done++;
    else if (item.status === "in_progress") active++;
  }
  const badge = $("#tasksCountBadge");
  if (badge) {
    badge.textContent = `${done}/${total}`;
    badge.classList.toggle("hidden", total === 0);
    badge.classList.toggle("is-done", total > 0 && done === total);
  }
  const progText = $("#tasksProgressText");
  if (progText) {
    progText.textContent = total > 0 ? t("tasks_progress", { done, total }) : "";
  }
  const fill = $("#tasksProgressFill");
  const activeBar = $("#tasksProgressActive");
  if (fill) fill.style.transform = `scaleX(${total > 0 ? done / total : 0})`;
  if (activeBar) activeBar.style.transform = `scaleX(${total > 0 ? (done + active) / total : 0})`;
}

function isTasksModalDirty() {
  return !!(tasksCtx?.dirty || $("#tasksQuickInput")?.value?.trim());
}

function markTasksDirty() {
  if (!tasksCtx) return;
  tasksCtx.dirty = true;
  tasksCtx.escArmed = false;
}

function syncTasksControls() {
  const ctx = tasksCtx;
  if (!ctx) return;
  const ready = ctx.ready && ctx.writable && !ctx.pending;
  let hasValidItem = false;
  for (let i = 0; i < ctx.items.length; i++) {
    if (String(ctx.items[i].content || "").trim().length > 0) {
      hasValidItem = true;
      break;
    }
  }
  const saveBtn = $("#tasksSaveBtn");
  if (saveBtn) {
    saveBtn.disabled = !ready || !hasValidItem;
    saveBtn.setAttribute("aria-busy", String(ctx.pending));
    const saveStateKey = `${ctx.pending ? 1 : 0}|${CUR_LANG}`;
    if (saveBtn.dataset.btnState !== saveStateKey) {
      saveBtn.dataset.btnState = saveStateKey;
      saveBtn.innerHTML = ctx.pending
        ? `${ico("loader", "spin")}<span>${esc(t("tasks_saving"))}</span>`
        : `${ico("check")}<span>${esc(t("tasks_save"))}</span>`;
    }
  }
  const quickInput = $("#tasksQuickInput");
  if (quickInput) quickInput.disabled = !ready;
  const addBtn = $("#tasksAddBtn");
  if (addBtn) addBtn.disabled = !ready || !quickInput?.value?.trim();
  const reloadBtn = $("#tasksReloadBtn");
  if (reloadBtn) reloadBtn.disabled = ctx.pending || ctx.reading;
  const loadState = $("#tasksLoadState");
  const loadTxt = ctx.reading ? t("tasks_loading") : "";
  if (loadState && loadState.textContent !== loadTxt) loadState.textContent = loadTxt;
  const sourceTag = $("#tasksSourceTag");
  if (sourceTag) {
    const srcKey = ctx.source === "update_plan"
      ? "tasks_source_update_plan"
      : ctx.source === "todo_write"
        ? "tasks_source_todo_write"
        : "";
    const srcTxt = srcKey ? t(srcKey) : "";
    if (sourceTag.textContent !== srcTxt) sourceTag.textContent = srcTxt;
    sourceTag.classList.toggle("hidden", !srcKey);
  }
  const modeRow = $("#tasksModeRow");
  if (modeRow) modeRow.classList.toggle("hidden", !ctx.canUpdateLatest);
  const modeKey = `${ready ? 1 : 0}|${ctx.mode || ""}`;
  if (ctx._modeKey !== modeKey) {
    ctx._modeKey = modeKey;
    for (const btn of $$("[data-task-mode]", $("#tasksModeSeg"))) {
      const selected = btn.dataset.taskMode === ctx.mode;
      btn.setAttribute("aria-checked", String(selected));
      btn.tabIndex = selected ? 0 : -1;
      btn.disabled = !ready;
    }
  }
  const hint = $("#tasksHint");
  if (hint) {
    const hintTxt = ctx.ready
      ? t(ctx.canUpdateLatest ? "tasks_hint_existing" : "tasks_hint_new")
      : "";
    if (hint.textContent !== hintTxt) hint.textContent = hintTxt;
  }
  const rowsKey = `${ready ? 1 : 0}|${ctx.pending ? 1 : 0}|${ctx.items.length}`;
  if (ctx._rowsKey !== rowsKey) {
    ctx._rowsKey = rowsKey;
    for (const row of $$(".task-row", $("#tasksList"))) {
      const idx = Number(row.dataset.idx);
      const statusBtn = row.querySelector(".task-status-btn");
      const input = row.querySelector(".task-input");
      const upBtn = row.querySelector('[data-task-act="up"]');
      const downBtn = row.querySelector('[data-task-act="down"]');
      const rmBtn = row.querySelector('[data-task-act="remove"]');
      if (statusBtn) statusBtn.disabled = !ready;
      if (input) input.disabled = !ready;
      if (upBtn) upBtn.disabled = !ready || idx <= 0;
      if (downBtn) downBtn.disabled = !ready || idx >= ctx.items.length - 1;
      if (rmBtn) rmBtn.disabled = !ready;
    }
  }
  syncTasksProgress();
}

function renderTasksList(focusIndex = null, caretEnd = true) {
  const ctx = tasksCtx;
  const list = $("#tasksList");
  if (!ctx || !list) return;
  ctx._rowsKey = "";
  if (!ctx.items.length) {
    list.innerHTML = `<div class="tasks-empty">${ico("list-checks")}<span>${esc(t("tasks_empty"))}</span></div>`;
    syncTasksControls();
    return;
  }
  list.innerHTML = ctx.items.map((item, idx) => {
    const st = normalizeTaskStatus(item.status);
    const stCls = `is-${st.replace("_", "-")}`;
    const stLabel = taskStatusLabel(st);
    return `<div class="task-row ${stCls}" data-idx="${idx}">`
      + `<button type="button" class="task-status-btn ${stCls}" data-task-act="status" title="${escAttr(stLabel)}" aria-label="${escAttr(stLabel)}">${ico("check")}</button>`
      + `<input type="text" class="task-input" data-task-input="${idx}" value="${escAttr(item.content)}" placeholder="${escAttr(t("tasks_add_ph"))}" autocomplete="off" spellcheck="false">`
      + `<div class="task-row-acts">`
      + `<button type="button" class="task-act-btn" data-task-act="up" title="${escAttr(t("tasks_move_up"))}" aria-label="${escAttr(t("tasks_move_up"))}">${ico("arrow-up")}</button>`
      + `<button type="button" class="task-act-btn" data-task-act="down" title="${escAttr(t("tasks_move_down"))}" aria-label="${escAttr(t("tasks_move_down"))}">${ico("arrow-down")}</button>`
      + `<button type="button" class="task-act-btn is-danger" data-task-act="remove" title="${escAttr(t("tasks_remove"))}" aria-label="${escAttr(t("tasks_remove"))}">${ico("trash")}</button>`
      + `</div></div>`;
  }).join("");
  syncTasksControls();
  if (focusIndex !== null && focusIndex >= 0 && focusIndex < ctx.items.length) {
    const inp = list.querySelector(`.task-input[data-task-input="${focusIndex}"]`);
    if (inp) {
      inp.focus({ preventScroll: true });
      if (caretEnd) {
        const len = inp.value.length;
        try { inp.setSelectionRange(len, len); } catch {}
      }
    }
  }
}

function addTaskItem(text, status = "pending", insertIndex = null) {
  const ctx = tasksCtx;
  if (!ctx || !ctx.ready || !ctx.writable || ctx.pending) return -1;
  const content = String(text ?? "");
  const st = normalizeTaskStatus(status);
  const entry = { content, status: st };
  let idx;
  if (insertIndex !== null && insertIndex >= 0 && insertIndex <= ctx.items.length) {
    ctx.items.splice(insertIndex, 0, entry);
    idx = insertIndex;
  } else {
    ctx.items.push(entry);
    idx = ctx.items.length - 1;
  }
  markTasksDirty();
  showTasksError(null);
  return idx;
}

async function loadClaudeTasks(context, { preserveItems = false } = {}) {
  if (tasksCtx !== context || context.reading || context.pending) return;
  const request = ++context.request;
  context.reading = true;
  if (!preserveItems) context.ready = false;
  syncTasksControls();
  try {
    const info = await rpc("claude_tasks_info", context.provider, { cid: context.cid });
    if (tasksCtx !== context || context.request !== request || !$("#tasksModal")?.classList.contains("open")) return;
    context.revision = info.revision || null;
    context.writable = info.writable !== false;
    context.canUpdateLatest = !!info.can_update_latest;
    context.source = typeof info.source === "string" ? info.source : "";
    context.ready = !!context.revision;
    if (!preserveItems) {
      context.items = Array.isArray(info.items)
        ? info.items.map((it) => ({
            content: String(it?.content || ""),
            status: normalizeTaskStatus(it?.status),
          }))
        : [];
      context.mode = context.canUpdateLatest ? "update_latest" : "append";
      context.dirty = false;
      context.escArmed = false;
      if (!context.writable) showTasksError(info.lock_reason || t("status_ro"));
      renderTasksList();
    } else {
      if (!context.canUpdateLatest && context.mode === "update_latest") context.mode = "append";
      if (!context.writable) showTasksError(info.lock_reason || t("status_ro"));
      syncTasksControls();
    }
  } catch (error) {
    if (!preserveItems && tasksCtx === context && context.request === request) showTasksError(error);
  } finally {
    context.reading = false;
    if (tasksCtx === context && context.request === request) syncTasksControls();
  }
}

async function openTasksModal(provider, cid) {
  if (provider !== "claude" || transcriptMutationPending({ provider, cid })) return;
  if (STATE.active?.provider === provider && STATE.active.id === cid
      && (STATE.active.readonlyBackup || STATE.active.writable === false || !canMutateTranscript())) return;
  const conv = findConvByKey(provider, cid);
  if (conv?.writable === false || !guardNotRunning(provider)) return;
  const context = tasksCtx = {
    provider,
    cid,
    ready: false,
    pending: false,
    reading: false,
    dirty: false,
    escArmed: false,
    request: 0,
    revision: null,
    items: [],
    canUpdateLatest: false,
    source: "",
    mode: "append",
    writable: false,
    _modeKey: "",
    _rowsKey: "",
  };
  const titleEl = $("#tasksChatTitle");
  if (titleEl) titleEl.textContent = conv?.title || cid;
  const quickInput = $("#tasksQuickInput");
  if (quickInput) quickInput.value = "";
  showTasksError(null);
  renderTasksList();
  openModal("tasksModal");
  await loadClaudeTasks(context);
  if (tasksCtx === context && context.ready && $("#tasksModal")?.classList.contains("open")) {
    $("#tasksQuickInput")?.focus({ preventScroll: true });
  }
}

async function saveClaudeTasks() {
  const context = tasksCtx;
  if (!context?.ready || !context.writable || context.pending) return;
  const items = context.items
    .map((it) => ({ content: String(it.content || "").trim(), status: normalizeTaskStatus(it.status) }))
    .filter((it) => it.content.length > 0);
  if (!items.length) {
    showTasksError(t("tasks_need_one"));
    $("#tasksQuickInput")?.focus();
    return;
  }
  if (!guardNotRunning(context.provider) || !beginTranscriptMutation(context)) return;
  context.pending = true;
  showTasksError(null);
  syncTasksControls();
  updateThreadNoticesBtn();
  let changed = false;
  try {
    const mode = context.canUpdateLatest && context.mode === "update_latest" ? "update_latest" : "append";
    const result = await rpc("save_claude_tasks", context.provider, {
      cid: context.cid,
      revision: context.revision,
      items,
      mode,
      confirm: true,
    });
    const job = await waitJob(result.job_id);
    const rep = job.result || {};
    changed = rep.changed !== false;
    context.ready = false;
    context.dirty = false;
    context.escArmed = false;
    context.pending = false;
    if (tasksCtx === context) closeModal("tasksModal", { force: true });
    invalidateThreadCache(context.provider, context.cid);
    await finishTranscriptMutation(context, changed);
    const bdir = rep.backup || null;
    toast(
      t("tasks_saved"),
      "ok",
      bdir ? {
        label: t("toast_undo"),
        onClick: async () => {
          try {
            const rr = await rpc("restore", context.provider, { backup_dir: bdir, confirm: true });
            await waitJob(rr.job_id);
            toast(t("toast_restored"), "ok");
            invalidateThreadCache(context.provider, context.cid);
            const pRefresh = refreshAll(true);
            if (STATE.active?.provider === context.provider && STATE.active.id === context.cid) {
              await openThread(context.provider, context.cid, { preserveSys: true });
            }
            pRefresh.catch(() => {});
          } catch (err) {
            toast(err.message || String(err), "err");
          }
        },
      } : null
    );
    scheduleBackgroundRefresh();
  } catch (error) {
    context.pending = false;
    await finishTranscriptMutation(context, changed);
    if (tasksCtx === context) {
      showTasksError(error);
      await loadClaudeTasks(context, { preserveItems: true });
    } else {
      toast(error.message || String(error), "err");
    }
  } finally {
    context.pending = false;
    if (tasksCtx === context) syncTasksControls();
    updateThreadNoticesBtn();
  }
}

$("#threadTasksBtn")?.addEventListener("click", () => {
  if (STATE.active) openTasksModal(STATE.active.provider, STATE.active.id);
});
$("#tasksSaveBtn")?.addEventListener("click", saveClaudeTasks);
$("#tasksReloadBtn")?.addEventListener("click", () => {
  if (!tasksCtx || tasksCtx.pending || tasksCtx.reading) return;
  showTasksError(null);
  loadClaudeTasks(tasksCtx);
});
$("#tasksAddBtn")?.addEventListener("click", () => {
  const input = $("#tasksQuickInput");
  if (!input || !tasksCtx?.ready || tasksCtx.pending) return;
  const val = input.value.trim();
  if (!val) return;
  const idx = addTaskItem(val, "pending");
  input.value = "";
  if (idx >= 0) renderTasksList();
  input.focus({ preventScroll: true });
  const list = $("#tasksList");
  if (list) list.scrollTop = list.scrollHeight;
});
$("#tasksQuickInput")?.addEventListener("input", () => {
  if (tasksCtx) tasksCtx.escArmed = false;
  syncTasksControls();
});
$("#tasksQuickInput")?.addEventListener("keydown", (event) => {
  if (event.key !== "Enter" || event.isComposing) return;
  if (event.ctrlKey || event.metaKey) {
    event.preventDefault();
    event.stopPropagation();
    saveClaudeTasks();
    return;
  }
  if (event.shiftKey || event.altKey) return;
  event.preventDefault();
  const input = $("#tasksQuickInput");
  if (!input || !tasksCtx?.ready || tasksCtx.pending) return;
  const val = input.value.trim();
  if (!val) return;
  addTaskItem(val, "pending");
  input.value = "";
  renderTasksList();
  input.focus({ preventScroll: true });
  const list = $("#tasksList");
  if (list) list.scrollTop = list.scrollHeight;
});
$("#tasksQuickInput")?.addEventListener("paste", (event) => {
  const text = event.clipboardData?.getData("text/plain") || "";
  if (!/\r?\n/.test(text) || !tasksCtx?.ready || tasksCtx.pending) return;
  const parsed = parsePastedTaskLines(text);
  if (!parsed.length) return;
  event.preventDefault();
  for (const item of parsed) addTaskItem(item.content, item.status);
  const input = $("#tasksQuickInput");
  if (input) input.value = "";
  renderTasksList();
  const list = $("#tasksList");
  if (list) list.scrollTop = list.scrollHeight;
});
$("#tasksList")?.addEventListener("click", (event) => {
  const btn = event.target.closest("[data-task-act]");
  if (!btn || btn.disabled || !tasksCtx?.ready || tasksCtx.pending) return;
  const row = btn.closest(".task-row");
  if (!row) return;
  const idx = Number(row.dataset.idx);
  if (idx < 0 || idx >= tasksCtx.items.length) return;
  const act = btn.dataset.taskAct;
  if (act === "status") {
    tasksCtx.items[idx].status = nextTaskStatus(tasksCtx.items[idx].status);
    markTasksDirty();
    const st = tasksCtx.items[idx].status;
    const stCls = `is-${st.replace("_", "-")}`;
    const stLabel = taskStatusLabel(st);
    row.classList.remove("is-pending", "is-in-progress", "is-completed");
    row.classList.add(stCls);
    btn.classList.remove("is-pending", "is-in-progress", "is-completed");
    btn.classList.add(stCls);
    btn.title = stLabel;
    btn.setAttribute("aria-label", stLabel);
    syncTasksControls();
  } else if (act === "up" && idx > 0) {
    const tmp = tasksCtx.items[idx - 1];
    tasksCtx.items[idx - 1] = tasksCtx.items[idx];
    tasksCtx.items[idx] = tmp;
    markTasksDirty();
    renderTasksList(idx - 1, true);
  } else if (act === "down" && idx < tasksCtx.items.length - 1) {
    const tmp = tasksCtx.items[idx + 1];
    tasksCtx.items[idx + 1] = tasksCtx.items[idx];
    tasksCtx.items[idx] = tmp;
    markTasksDirty();
    renderTasksList(idx + 1, true);
  } else if (act === "remove") {
    tasksCtx.items.splice(idx, 1);
    markTasksDirty();
    const nextIdx = tasksCtx.items.length ? Math.min(idx, tasksCtx.items.length - 1) : null;
    renderTasksList(nextIdx, true);
    if (nextIdx === null) $("#tasksQuickInput")?.focus({ preventScroll: true });
  }
});
$("#tasksList")?.addEventListener("input", (event) => {
  const inp = event.target.closest(".task-input");
  if (!inp || !tasksCtx?.ready || tasksCtx.pending) return;
  const idx = Number(inp.dataset.taskInput);
  if (idx < 0 || idx >= tasksCtx.items.length) return;
  tasksCtx.items[idx].content = inp.value;
  markTasksDirty();
  showTasksError(null);
  syncTasksControls();
});
$("#tasksList")?.addEventListener("keydown", (event) => {
  const inp = event.target.closest(".task-input");
  if (!inp || !tasksCtx?.ready || tasksCtx.pending) return;
  const idx = Number(inp.dataset.taskInput);
  if (idx < 0 || idx >= tasksCtx.items.length) return;
  if (event.key === "Enter" && !event.isComposing) {
    if (event.ctrlKey || event.metaKey) {
      event.preventDefault();
      event.stopPropagation();
      saveClaudeTasks();
      return;
    }
    if (!event.shiftKey && !event.altKey) {
      event.preventDefault();
      const newIdx = addTaskItem("", "pending", idx + 1);
      renderTasksList(newIdx, true);
    }
  } else if (event.key === "Backspace" && inp.value === "") {
    event.preventDefault();
    tasksCtx.items.splice(idx, 1);
    markTasksDirty();
    const prevIdx = idx > 0 ? idx - 1 : (tasksCtx.items.length ? 0 : null);
    renderTasksList(prevIdx, true);
    if (prevIdx === null) $("#tasksQuickInput")?.focus({ preventScroll: true });
  } else if (event.altKey && event.key === "ArrowUp" && idx > 0) {
    event.preventDefault();
    const tmp = tasksCtx.items[idx - 1];
    tasksCtx.items[idx - 1] = tasksCtx.items[idx];
    tasksCtx.items[idx] = tmp;
    markTasksDirty();
    renderTasksList(idx - 1, true);
  } else if (event.altKey && event.key === "ArrowDown" && idx < tasksCtx.items.length - 1) {
    event.preventDefault();
    const tmp = tasksCtx.items[idx + 1];
    tasksCtx.items[idx + 1] = tasksCtx.items[idx];
    tasksCtx.items[idx] = tmp;
    markTasksDirty();
    renderTasksList(idx + 1, true);
  }
});
$("#tasksList")?.addEventListener("paste", (event) => {
  const inp = event.target.closest(".task-input");
  if (!inp || !tasksCtx?.ready || tasksCtx.pending) return;
  const text = event.clipboardData?.getData("text/plain") || "";
  if (!/\r?\n/.test(text)) return;
  const parsed = parsePastedTaskLines(text);
  if (!parsed.length) return;
  event.preventDefault();
  const idx = Number(inp.dataset.taskInput);
  if (idx < 0 || idx >= tasksCtx.items.length) return;
  const replaceCurrent = !inp.value.trim();
  if (replaceCurrent) {
    tasksCtx.items.splice(idx, 1, ...parsed);
    markTasksDirty();
    renderTasksList(idx + parsed.length - 1, true);
  } else {
    tasksCtx.items.splice(idx + 1, 0, ...parsed);
    markTasksDirty();
    renderTasksList(idx + parsed.length, true);
  }
});
$("#tasksModeSeg")?.addEventListener("click", (event) => {
  const btn = event.target.closest("[data-task-mode]");
  if (!btn || btn.disabled || !tasksCtx || tasksCtx.pending) return;
  tasksCtx.mode = btn.dataset.taskMode === "update_latest" ? "update_latest" : "append";
  tasksCtx.escArmed = false;
  syncTasksControls();
});
$("#tasksModeSeg")?.addEventListener("keydown", (event) => {
  const buttons = $$("[data-task-mode]:not(:disabled)", $("#tasksModeSeg"));
  const current = buttons.indexOf(event.target.closest("[data-task-mode]"));
  if (current < 0 || !["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
  event.preventDefault();
  const next = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1
    : (current + (event.key === "ArrowLeft" ? -1 : 1) + buttons.length) % buttons.length;
  buttons[next].click();
  buttons[next].focus();
});

const WELCOME_GREETS = ["Привет", "Hello", "Привіт", "Bonjour", "Hola", "こんにちは"];
const WELCOME_THEMES = ["graphite", "light", "neko_night", "neko_sakura", "neko_matcha", "manul_steppe", "manul_snow", "manul_dune"];
let welcomeCycleTimer = 0;
let welcomeCycleIndex = 0;

function stopWelcomeCycle() {
  if (welcomeCycleTimer) {
    clearInterval(welcomeCycleTimer);
    welcomeCycleTimer = 0;
  }
}

function renderWelcomeGreetWord(word) {
  const host = $("#welcomeGreetCycle");
  if (!host) return;
  host.innerHTML = `<span class="welcome-greet-word">${esc(word)}</span>`;
}

function startWelcomeCycle() {
  stopWelcomeCycle();
  const startMap = { ru: 0, en: 1, uk: 2 };
  welcomeCycleIndex = startMap[CUR_LANG] ?? 0;
  renderWelcomeGreetWord(WELCOME_GREETS[welcomeCycleIndex]);
  if (window.K1ttyAppearance?.isReducedMotion?.()) return;
  welcomeCycleTimer = setInterval(() => {
    const modal = $("#welcomeModal");
    if (!modal || !modal.classList.contains("open")) {
      stopWelcomeCycle();
      return;
    }
    if ($("#welcomeStage1")?.hidden) return;
    welcomeCycleIndex = (welcomeCycleIndex + 1) % WELCOME_GREETS.length;
    renderWelcomeGreetWord(WELCOME_GREETS[welcomeCycleIndex]);
  }, 2100);
}

function syncWelcomeBadge(theme) {
  const badge = $("#welcomeCatBadge");
  if (!badge) return;
  const svg = window.K1ttyAppearance?.renderCatSvg?.(theme, "cat-art-welcome");
  if (svg) {
    badge.innerHTML = svg;
  } else {
    badge.innerHTML = `<svg class="welcome-brand-fallback" aria-hidden="true"><use href="#i-brand"/></svg>`;
  }
}

function renderWelcomeThemes() {
  const grid = $("#welcomeThemeGrid");
  if (!grid || !window.K1ttyAppearance) return;
  const active = window.K1ttyAppearance.getSettings().theme;
  grid.innerHTML = WELCOME_THEMES.map((name) => {
    const label = window.K1ttyAppearance.getThemeLabel(name, CUR_LANG);
    const catSvg = window.K1ttyAppearance.renderCatSvg(name, "cat-art-tile");
    const catMarkup = catSvg ? `<span class="appearance-theme-cat">${catSvg}</span>` : "";
    const isCat = !!catSvg;
    return `<button type="button" class="welcome-theme-card${isCat ? " is-cat-theme" : ""}" data-welcome-theme="${name}" role="radio" aria-checked="${active === name ? "true" : "false"}">
      <span class="appearance-theme-preview welcome-theme-thumb appearance-theme-${name}" aria-hidden="true">
        <span class="appearance-mini-sidebar"><i></i><i></i><i></i></span>
        <span class="appearance-mini-content"><i></i><i></i></span>
        ${catMarkup}
      </span>
      <span class="welcome-theme-label">${esc(label)}</span>
    </button>`;
  }).join("");
  syncWelcomeBadge(active);
}

function syncWelcomeControls() {
  $$("[data-welcome-lang]").forEach((btn) => {
    const active = btn.dataset.welcomeLang === CUR_LANG;
    btn.setAttribute("aria-checked", active ? "true" : "false");
  });
  if ($("#welcomeModal")?.classList.contains("open")) {
    renderWelcomeThemes();
  }
}

function setWelcomeStep(step) {
  const sheet = $(".welcome-sheet");
  const s1 = $("#welcomeStage1");
  const s2 = $("#welcomeStage2");
  if (!sheet || !s1 || !s2) return;
  const isStep2 = step === 2;
  sheet.dataset.welcomeStep = isStep2 ? "2" : "1";
  s1.hidden = isStep2;
  s2.hidden = !isStep2;
  s1.classList.toggle("active", !isStep2);
  s2.classList.toggle("active", isStep2);
  $$("[data-welcome-dot]").forEach((dot) => {
    dot.classList.toggle("active", dot.dataset.welcomeDot === (isStep2 ? "2" : "1"));
  });
  if (isStep2) {
    renderWelcomeThemes();
    $("#welcomeStartBtn")?.focus({ preventScroll: true });
  } else {
    $("#welcomeNextBtn")?.focus({ preventScroll: true });
  }
}

function openWelcome() {
  const modal = $("#welcomeModal");
  if (!modal) return;
  syncWelcomeControls();
  renderWelcomeThemes();
  modal.classList.remove("open");
  void modal.offsetWidth;
  modal.classList.add("open");
  setWelcomeStep(1);
  startWelcomeCycle();
}

function dismissWelcome() {
  closeModal("welcomeModal");
}

$("#welcomeNextBtn")?.addEventListener("click", () => setWelcomeStep(2));
$("#welcomeBackBtn")?.addEventListener("click", () => setWelcomeStep(1));
$("#welcomeSkipBtn")?.addEventListener("click", dismissWelcome);
$("#welcomeStartBtn")?.addEventListener("click", dismissWelcome);
$("#openWelcomeBtn")?.addEventListener("click", () => openWelcome());

$("#welcomeLangSeg")?.addEventListener("click", (event) => {
  const btn = event.target.closest("[data-welcome-lang]");
  if (!btn) return;
  setLang(btn.dataset.welcomeLang);
  startWelcomeCycle();
});

$("#welcomeThemeGrid")?.addEventListener("click", (event) => {
  const card = event.target.closest("[data-welcome-theme]");
  if (!card || !window.K1ttyAppearance) return;
  window.K1ttyAppearance.update({ theme: card.dataset.welcomeTheme });
  renderWelcomeThemes();
});

window.addEventListener("k1tty:appearancechange", () => {
  if ($("#welcomeModal")?.classList.contains("open")) {
    renderWelcomeThemes();
  }
});

let cutCtx = null;
async function openCut(key, mode) {
  if (!canMutateTranscript()) return;
  const { provider, id } = STATE.active;
  if (!guardNotRunning(provider)) return;
  const context = cutCtx = { provider, cid: id, key, mode, revision: null, writable: false, ready: false, pending: false };

  $("#cutTitle").textContent = mode === "head" ? t("cut_head_title") : t("cut_tail_title");
  $("#cutStats").innerHTML = `<div class="stat-box"><div class="skel-bar skel-w50"></div><span>${esc(t("calc"))}</span></div>`;
  $("#cutPreview").innerHTML = `<div class="skel-item"><div class="skel-bar skel-w90"></div><div class="skel-bar skel-w75"></div></div>`;

  const applyBtn = $("#cutApplyBtn");
  disarmButton(applyBtn);
  applyBtn.disabled = true;
  applyBtn.querySelector(".arm-label").textContent = t("delete");

  openModal("cutModal");
  startLoad();
  try {
    const r = await rpc("preview_cut", provider, { cid: id, key, mode });
    if (cutCtx !== context || !$("#cutModal").classList.contains("open")) return;
    context.revision = r.revision;
    context.writable = !!r.writable;
    context.ready = true;
    const rep = r.report;

    const stats = [];
    stats.push(`<div class="stat-box red"><b>${rep.steps_count ?? 0}</b><span>${esc(t("stats_items"))}</span></div>`);
    if (rep.raw_count != null) {
      stats.push(`<div class="stat-box red"><b>${rep.raw_count}</b><span>${esc(localizeRawLabel(rep.raw_label))}</span></div>`);
    }
    if (rep.bytes != null) {
      stats.push(`<div class="stat-box"><b>${fmtSize(rep.bytes)}</b><span>${esc(t("stats_size"))}</span></div>`);
    }
    $("#cutStats").innerHTML = stats.join("");

    const rows = (rep.steps_preview || []).map((p) =>
      `<div class="pl-row"><span class="pl-key">${esc(p.key)}</span><span class="pl-lbl">${esc(localizeKind(p.label))}</span><span class="pl-txt">${esc(p.text || "")}</span></div>`
    ).join("");
    $("#cutPreview").innerHTML = rows || `<div class="list-empty">${esc(t("no_preview"))}</div>`;
    applyBtn.disabled = !r.writable;
  } catch (e) {
    if (cutCtx === context && $("#cutModal").classList.contains("open")) {
      closeModal("cutModal", { force: true });
      toast(e.message, "err");
    }
  } finally {
    stopLoad();
  }
}

$("#cutApplyBtn").onclick = () => {
  if (!cutCtx?.ready || !cutCtx.writable || cutCtx.pending) return;
  const context = cutCtx;
  const btn = $("#cutApplyBtn");
  handleArmedClick(btn, t("confirm"), async () => {
    if (cutCtx !== context || context.pending || !beginTranscriptMutation(context)) return;
    context.pending = true;
    btn.disabled = true;
    btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("deleting"))}</span>`;
    try {
      const r = await rpc("apply_cut", context.provider, {
        cid: context.cid,
        key: context.key,
        mode: context.mode,
        revision: context.revision,
        confirm: true,
      });
      const job = await waitJob(r.job_id);
      context.ready = false;
      context.pending = false;
      if (cutCtx === context) closeModal("cutModal", { force: true });
      await finishTranscriptMutation(context, true);
      showReport(t("done"), job.result);
    } catch (e) {
      await finishTranscriptMutation(context, false);
      toast(e.message, "err");
    } finally {
      context.pending = false;
      if (cutCtx === context) {
        btn.disabled = !context.ready || !context.writable;
        btn.innerHTML = `${ico("trash")}<span class="arm-label">${esc(t("delete"))}</span><span class="arm-bar"></span>`;
      }
    }
  });
};

async function executeDeleteSingle(btn, key) {
  if (!canMutateTranscript()) return;
  const { provider, id } = STATE.active;
  const context = { provider, cid: id };
  if (!beginTranscriptMutation(context)) return;
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("deleting"))}</span>`;
  try {
    const r = await rpc("delete_single", provider, { cid: id, key, confirm: true });
    await waitJob(r.job_id);
    toast(t("toast_step_deleted"), "ok");
    if (btn.isConnected && STATE.active?.provider === provider && STATE.active.id === id && !STATE.active.readonlyBackup) {
      const anchor = captureTranscriptAnchor();
      const row = btn.closest(".msg-block, .tool-block, .notice-block");
      if (row?.dataset?.key) feedRowMap.delete(row.dataset.key);
      row?.remove();
      restoreTranscriptAnchor(anchor);
      feedScrollbar?.update();
    }
    await finishTranscriptMutation(context, true);
    scheduleBackgroundRefresh();
  } catch (e) {
    await finishTranscriptMutation(context, false);
    toast(e.message, "err");
    btn.disabled = false;
    btn.innerHTML = `${ico("x")}<span class="arm-label">${esc(t("delete"))}</span><span class="arm-bar"></span>`;
  }
}

function showReport(title, report) {
  $("#repTitle").textContent = title;
  let html = "";
  const rep = (report && typeof report === "object") ? report : {};

  if (Array.isArray(rep.warns)) {
    for (const w of rep.warns) {
      if (w) html += `<div class="note warn">${ico("warn")}<span>${esc(localizeBackendText(w))}</span></div>`;
    }
  }

  if (Array.isArray(rep.leaks)) {
    if (rep.leaks.length) {
      html += `<div class="note err">${ico("warn")}<span>${esc(t("leaks_found", { n: rep.leaks.length }))}</span></div>`;
    } else {
      html += `<div class="note ok">${ico("search")}<span>${esc(t("leaks_none"))}</span></div>`;
    }
  }

  const rows = [];
  rows.push({
    key: t("rep_status"),
    html: `<span class="rep-badge ok">${ico("check")}<span>${esc(t("rep_ok"))}</span></span>`,
  });

  if (rep.integrity_check) {
    const ok = String(rep.integrity_check).toLowerCase() === "ok";
    rows.push({
      key: t("rep_integrity"),
      html: `<span class="rep-badge ${ok ? "ok" : "muted"}">${esc(String(rep.integrity_check).toUpperCase())}</span>`,
    });
  }

  const targetId = rep.session_id || rep.conversation_id || rep.tid || rep.deleted || "";
  if (targetId) {
    const shortId = String(targetId).length > 26 ? String(targetId).slice(0, 24) + "..." : String(targetId);
    rows.push({
      key: t("rep_dialog"),
      html: `<span title="${esc(targetId)}">${esc(shortId)}</span>`,
    });
  }

  if (rep.step_index != null) {
    rows.push({ key: t("rep_step"), html: `<span>#${esc(String(rep.step_index))}</span>` });
  } else if (rep.seq != null) {
    rows.push({ key: t("rep_step"), html: `<span>#${esc(String(rep.seq))}</span>` });
  }

  const removedCnt = rep.steps_deleted ?? rep.deleted_messages ?? rep.messages_deleted ?? rep.lines_removed ?? rep.removed_lines;
  if (removedCnt != null && Number(removedCnt) > 0) {
    rows.push({ key: t("rep_removed"), html: `<span>${esc(String(removedCnt))}</span>` });
  }
  if (rep.lines_patched != null && Number(rep.lines_patched) > 0) {
    rows.push({ key: t("rep_patched"), html: `<span>${esc(String(rep.lines_patched))}</span>` });
  }
  const turnsCnt = rep.turns_unlocked ?? rep.turns_locked;
  if (turnsCnt != null && Number(turnsCnt) > 0) {
    rows.push({ key: t("rep_turns"), html: `<span>${esc(String(turnsCnt))}</span>` });
  }
  if (rep.files_removed != null && Number(rep.files_removed) > 0) {
    rows.push({ key: t("rep_files_removed"), html: `<span>${esc(String(rep.files_removed))}</span>` });
  }
  const freedBytes = rep.bytes_freed ?? rep.bytes_removed ?? rep.freed_bytes;
  if (freedBytes != null && Number(freedBytes) > 0) {
    rows.push({ key: t("rep_freed"), html: `<span>${fmtSize(Number(freedBytes))}</span>` });
  }

  if (rep.backup) {
    const fullPath = String(rep.backup);
    const parts = fullPath.replace(/\\/g, "/").split("/").filter(Boolean);
    const shortName = parts[parts.length - 1] || fullPath;
    rows.push({
      key: t("rep_backup"),
      html: `<span title="${escAttr(fullPath)}">${esc(shortName)}</span><button type="button" class="rep-copy-btn" data-reveal-path="${escAttr(fullPath)}" title="${escAttr(t("reveal_in_explorer"))}" aria-label="${escAttr(t("reveal_in_explorer"))}">${ico("folder")}</button><button type="button" class="rep-copy-btn" data-copy-path="${escAttr(fullPath)}" title="${escAttr(t("rep_copy_path"))}" aria-label="${escAttr(t("rep_copy_path"))}">${ico("copy")}</button>`,
    });
  } else if ("backup" in rep) {
    rows.push({
      key: t("rep_backup"),
      html: `<span class="rep-badge muted">${esc(t("rep_backup_off"))}</span>`,
    });
  }

  html += `<div class="rep-summary"><div class="rep-card">${rows.map((r) => `
    <div class="rep-row">
      <span class="rep-key">${esc(r.key)}</span>
      <span class="rep-val">${r.html}</span>
    </div>`).join("")}</div></div>`;

  const body = $("#repBody");
  body.innerHTML = html;
  body.querySelectorAll("[data-copy-path]").forEach((btn) => {
    btn.onclick = async () => {
      try {
        await window.K1ttyDesktop.writeText(btn.dataset.copyPath || "");
        toast(t("rep_path_copied"), "ok");
      } catch {}
    };
  });
  openModal("repModal");
}

$("#repCloseBtn").onclick = async () => {
  closeModal("repModal");
  scheduleBackgroundRefresh();
};

let bkModalCtx = { provider: "all", cid: null, totalCount: 0, totalBytes: 0, pending: false };
let bkModalReqId = 0;

function updateBkModalHeader() {
  const badge = $("#bkTotalBadge");
  const delAllBtn = $("#bkDeleteAllBtn");
  const searchWrap = $("#bkSearchWrap");
  if (bkModalCtx.totalCount > 0) {
    badge.textContent = `${bkModalCtx.totalCount} · ${fmtSize(bkModalCtx.totalBytes)}`;
    badge.classList.remove("hidden");
    delAllBtn.classList.remove("hidden");
    searchWrap?.classList.remove("hidden");
  } else {
    badge.classList.add("hidden");
    delAllBtn.classList.add("hidden");
    searchWrap?.classList.add("hidden");
  }
}

function renderBkEmptyState() {
  return `<div class="bk-empty-state">
    <span class="bk-empty-ico" aria-hidden="true">${ico("history")}</span>
    <div class="bk-empty-title">${esc(t("no_backups"))}</div>
    <div class="bk-empty-sub">${esc(t("auto_backup_hint"))}</div>
  </div>`;
}

function backupOpMeta(name) {
  const low = String(name || "").toLowerCase();
  if (low.includes("del_batch")) return { cls: "op-del", label: t("bk_op_batch_del") };
  if (low.includes("delete_conv")) return { cls: "op-del", label: t("bk_op_del_conv") };
  if (low.includes("del_single") || low.includes("_del_")) return { cls: "op-del", label: t("bk_op_del") };
  if (low.includes("cut")) return { cls: "op-cut", label: t("bk_op_cut") };
  if (low.includes("edit")) return { cls: "op-edit", label: t("bk_op_edit") };
  if (low.includes("slim")) return { cls: "", label: t("bk_op_slim") };
  if (low.includes("notice")) return { cls: "", label: t("bk_op_notice") };
  if (low.includes("lock")) return { cls: "op-cut", label: t("bk_op_lock") };
  if (low.includes("restore")) return { cls: "", label: t("bk_op_restore") };
  return null;
}

function filterBackupsDom() {
  const q = ($("#bkSearchInput")?.value || "").trim().toLowerCase();
  $("#bkSearchClearBtn")?.classList.toggle("hidden", !q);
  const list = $("#bkList");
  if (!list) return;
  const groups = list.querySelectorAll(".bk-group");
  if (!groups.length) return;
  let visibleRows = 0;
  for (let gi = 0; gi < groups.length; gi++) {
    const g = groups[gi];
    if (g.__bkTitle === undefined) {
      g.__bkTitle = (g.dataset.bkTitle || "").toLowerCase();
      g.__bkProv = (g.dataset.bkProv || "").toLowerCase();
    }
    const groupMatch = !q || g.__bkTitle.includes(q) || g.__bkProv.includes(q);
    let anyInGroup = false;
    const rows = g.querySelectorAll(".bk-row");
    for (let ri = 0; ri < rows.length; ri++) {
      const row = rows[ri];
      if (row.__bkSearch === undefined) row.__bkSearch = (row.dataset.bkSearch || "").toLowerCase();
      const show = groupMatch || row.__bkSearch.includes(q);
      if (row.classList.contains("hidden") === show) row.classList.toggle("hidden", !show);
      if (show) {
        anyInGroup = true;
        visibleRows++;
      }
    }
    if (g.classList.contains("hidden") === anyInGroup) g.classList.toggle("hidden", !anyInGroup);
  }
  let empty = list.querySelector(".bk-filter-empty");
  if (visibleRows === 0) {
    if (!empty) {
      empty = document.createElement("div");
      empty.className = "list-empty bk-filter-empty";
      list.appendChild(empty);
    }
    empty.textContent = t("bk_no_matches");
  } else {
    empty?.remove();
  }
}

$("#bkSearchInput")?.addEventListener("input", filterBackupsDom);
$("#bkSearchClearBtn")?.addEventListener("click", () => {
  const inp = $("#bkSearchInput");
  if (inp) {
    inp.value = "";
    inp.focus();
  }
  filterBackupsDom();
});

async function openBackups(provider = "all", cid = null) {
  const reqId = ++bkModalReqId;
  bkModalCtx = { provider, cid, totalCount: 0, totalBytes: 0, pending: false };
  $("#bkTitle").textContent = cid ? t("dialog_backups") : t("backups");
  $("#bkTotalBadge").classList.add("hidden");
  $("#bkDeleteAllBtn").classList.add("hidden");
  $("#bkSearchWrap")?.classList.add("hidden");
  if ($("#bkSearchInput")) $("#bkSearchInput").value = "";
  $("#bkSearchClearBtn")?.classList.add("hidden");
  $("#bkList").innerHTML = `<div class="skel-item"><div class="skel-bar skel-w75"></div><div class="skel-bar skel-w50"></div></div>`;
  openModal("bkModal");

  startLoad();
  try {
    const r = await rpc("backups", provider, { cid });
    if (reqId !== bkModalReqId) return;
    const groups = r.groups || [];
    bkModalCtx.totalCount = Number(r.total_count) || 0;
    bkModalCtx.totalBytes = Number(r.total_bytes) || 0;
    updateBkModalHeader();

    if (!groups.length) {
      $("#bkList").innerHTML = renderBkEmptyState();
      return;
    }
    $("#bkList").innerHTML = groups.map((g) => {
      const gTitle = g.title || g.cid;
      const rows = g.backups.map((b) => {
        const op = backupOpMeta(b.name);
        const searchStr = `${b.name} ${op ? op.label : ""}`;
        return `
        <div class="bk-row" data-bk-size="${Number(b.size) || 0}" data-bk-search="${esc(searchStr)}">
          <div class="bk-info">
            <span class="bk-name" title="${esc(b.dir)}">${esc(b.name)}</span>
            ${op ? `<span class="bk-op-tag ${op.cls}">${esc(op.label)}</span>` : ""}
            <span class="bk-size">${fmtSize(b.size || 0)}</span>
          </div>
          <div class="bk-actions">
            <button class="btn sm"
              data-act="inspect-bk"
              data-prov="${esc(b.provider)}"
              data-dir="${esc(b.dir)}"
              data-name="${esc(b.name)}"
              data-title="${esc(gTitle)}"
              title="${esc(t("inspect_bk"))}"
              ${b.inspectable === false ? "disabled" : ""}>
              ${ico("eye")}
              <span>${esc(t("inspect_bk"))}</span>
            </button>
            <button class="btn sm warn arm-btn"
              data-act="restore-bk"
              data-prov="${esc(b.provider)}"
              data-dir="${esc(b.dir)}"
              ${b.restorable ? "" : `disabled title="${esc(localizeBackendText(b.reason))}"`}>
              ${ico("restore")}
              <span class="arm-label">${esc(t("restore"))}</span>
              <span class="arm-bar"></span>
            </button>
            <button class="btn sm danger arm-btn"
              data-act="delete-bk"
              data-prov="${esc(b.provider)}"
              data-dir="${esc(b.dir)}"
              data-size="${Number(b.size) || 0}"
              title="${esc(t("delete"))}">
              ${ico("trash")}
              <span class="arm-label">${esc(t("delete"))}</span>
              <span class="arm-bar"></span>
            </button>
          </div>
        </div>`;
      }).join("");
      return `
        <div class="bk-group" data-bk-title="${esc(gTitle)}" data-bk-prov="${esc(g.provider)}">
          <div class="bk-group-head">
            ${aiImg(g.provider)}
            <span class="bk-group-title">${esc(gTitle)}</span>
          </div>
          ${rows}
        </div>`;
    }).join("");
    filterBackupsDom();
  } catch (e) {
    if (reqId !== bkModalReqId) return;
    $("#bkList").innerHTML = `<div class="note err">${ico("alert")}<span>${esc(localizeBackendText(e.message))}</span></div>`;
  } finally {
    stopLoad();
  }
}

async function executeRestore(btn, provider, dir) {
  const ctx = bkModalCtx;
  if (!ctx || ctx.pending) return;
  ctx.pending = true;
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("restoring"))}</span>`;
  try {
    const r = await rpc("restore", provider, { backup_dir: dir, confirm: true });
    const job = await waitJob(r.job_id);
    const restoredCid = job?.result?.cid || (STATE.active && !STATE.active.readonlyBackup && STATE.active.provider === provider ? STATE.active.id : null);
    invalidateThreadCache(provider, restoredCid);
    ctx.pending = false;
    if (bkModalCtx === ctx) closeModal("bkModal", { force: true });
    toast(t("toast_restored"), "ok");
    const pRefresh = refreshAll(false, { silent: true });
    if (STATE.active && !STATE.active.readonlyBackup) {
      await openThread(STATE.active.provider, STATE.active.id, { preserveSys: true });
    }
    pRefresh.catch(() => {});
  } catch (e) {
    ctx.pending = false;
    toast(e.message, "err");
    if (bkModalCtx === ctx && btn.isConnected) {
      btn.disabled = false;
      btn.innerHTML = `${ico("restore")}<span class="arm-label">${esc(t("restore"))}</span><span class="arm-bar"></span>`;
    }
  } finally {
    ctx.pending = false;
  }
}

async function executeDeleteBackup(btn, provider, dir) {
  const ctx = bkModalCtx;
  if (!ctx || ctx.pending) return;
  ctx.pending = true;
  const row = btn.closest(".bk-row");
  const grp = btn.closest(".bk-group");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("deleting"))}</span>`;
  try {
    const r = await rpc("delete_backup", provider, { backup_dir: dir, confirm: true });
    const job = await waitJob(r.job_id);
    const freed = Number(job.result?.freed_bytes) || Number(btn.dataset.size) || 0;
    if (STATE.active && STATE.active.readonlyBackup && STATE.active.backupDir === dir) {
      showOverview();
    }
    if (bkModalCtx === ctx) {
      row?.remove();
      if (grp && !grp.querySelector(".bk-row")) grp.remove();
      ctx.totalCount = Math.max(0, ctx.totalCount - 1);
      ctx.totalBytes = Math.max(0, ctx.totalBytes - freed);
      updateBkModalHeader();
      if (!$("#bkList .bk-row")) {
        $("#bkList").innerHTML = renderBkEmptyState();
      } else {
        filterBackupsDom();
      }
    }
    toast(t("toast_bk_deleted", { size: fmtSize(freed) }), "ok");
    rpc("backups_summary", "all", {}).then((bs) => {
      STATE.backupsSummary = bs;
      if (!STATE.active) renderOverview();
    }).catch(() => {});
  } catch (e) {
    toast(e.message, "err");
    if (bkModalCtx === ctx && btn.isConnected) {
      btn.disabled = false;
      btn.innerHTML = `${ico("trash")}<span class="arm-label">${esc(t("delete"))}</span><span class="arm-bar"></span>`;
    }
  } finally {
    ctx.pending = false;
  }
}

let deleteAllBkPending = false;
let deleteAllBkReqId = 0;

async function openDeleteAllBackups() {
  if (deleteAllBkPending || bkModalCtx?.pending) return;
  const reqId = ++deleteAllBkReqId;
  const listEl = $("#deleteAllBkList");
  const totalEl = $("#deleteAllBkTotal");
  const confirmBtn = $("#deleteAllBkConfirmBtn");
  listEl.innerHTML = `<div class="skel-item"><div class="skel-bar skel-w75"></div><div class="skel-bar skel-w50"></div></div>`;
  totalEl.innerHTML = "";
  confirmBtn.disabled = true;
  openModal("deleteAllBkModal");

  startLoad();
  try {
    const r = await rpc("backups_summary", "all", {});
    if (reqId !== deleteAllBkReqId || !$("#deleteAllBkModal")?.classList.contains("open")) return;
    const rows = (r.providers || []).filter((p) => p.count > 0);
    if (!rows.length) {
      listEl.innerHTML = `<div class="list-empty">${esc(t("no_backups"))}</div>`;
      totalEl.innerHTML = "";
      confirmBtn.disabled = true;
      return;
    }
    listEl.innerHTML = rows.map((p) => `
      <div class="del-bk-row">
        ${aiImg(p.provider)}
        <span class="del-bk-prov">${esc(p.name)}</span>
        <span class="del-bk-cnt">${esc(t("bk_count_lbl", { n: p.count }))}</span>
        <span class="del-bk-sz">${fmtSize(p.bytes)}</span>
      </div>`).join("");
    totalEl.innerHTML = `
      <span>${esc(t("bk_total_lbl"))}</span>
      <span>${esc(t("bk_count_lbl", { n: r.total_count }))} · ${fmtSize(r.total_bytes)}</span>`;
    confirmBtn.disabled = false;
  } catch (e) {
    if (reqId !== deleteAllBkReqId || !$("#deleteAllBkModal")?.classList.contains("open")) return;
    listEl.innerHTML = `<div class="note err">${ico("alert")}<span>${esc(localizeBackendText(e.message))}</span></div>`;
  } finally {
    stopLoad();
  }
}

async function executeDeleteAllBackups() {
  if (deleteAllBkPending) return;
  deleteAllBkReqId++;
  deleteAllBkPending = true;
  const btn = $("#deleteAllBkConfirmBtn");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("deleting_all"))}</span>`;
  try {
    const r = await rpc("delete_all_backups", "all", { confirm: true });
    const job = await waitJob(r.job_id);
    const res = job.result || {};
    const deleted = Number(res.total_deleted) || 0;
    const freed = Number(res.freed_bytes) || 0;
    const breakdown = res.breakdown || [];

    deleteAllBkPending = false;
    closeModal("deleteAllBkModal", { force: true });
    closeModal("bkModal", { force: true });
    if (STATE.active && STATE.active.readonlyBackup) {
      showOverview();
    }

    $("#repTitle").textContent = t("bk_cleanup_done");
    const rowsHtml = breakdown.map((b) => `
      <div class="del-bk-row">
        ${aiImg(b.provider)}
        <span class="del-bk-prov">${esc(b.name)}</span>
        <span class="del-bk-cnt">${esc(t("bk_count_lbl", { n: b.deleted_count }))}</span>
        <span class="del-bk-sz">${fmtSize(b.freed_bytes)}</span>
      </div>`).join("");
    $("#repBody").innerHTML = `
      <div class="stat-grid">
        <div class="stat-box"><b>${deleted}</b><span>${esc(t("bk_deleted_count"))}</span></div>
        <div class="stat-box"><b>${fmtSize(freed)}</b><span>${esc(t("bk_freed_space"))}</span></div>
      </div>
      ${rowsHtml ? `<div class="del-bk-list">${rowsHtml}</div>` : ""}`;
    openModal("repModal");
    toast(t("toast_all_bk_deleted", { n: deleted, size: fmtSize(freed) }), "ok");
    rpc("backups_summary", "all", {}).then((bs) => {
      STATE.backupsSummary = bs;
      if (!STATE.active) renderOverview();
    }).catch(() => {});
  } catch (e) {
    toast(e.message, "err");
  } finally {
    deleteAllBkPending = false;
    btn.disabled = false;
    btn.innerHTML = `${ico("trash")}<span>${esc(t("delete_all_confirm"))}</span>`;
  }
}

$("#bkDeleteAllBtn").onclick = openDeleteAllBackups;
$("#deleteAllBkConfirmBtn").onclick = executeDeleteAllBackups;

$("#backupBackToListBtn").onclick = () => {
  openBackups(bkModalCtx.provider || "all", bkModalCtx.cid || null);
};
$("#backupExitBtn").onclick = () => {
  const prev = STATE.active?.prevLive;
  if (prev && STATE.allConvs.some((c) => c.provider === prev.provider && c.id === prev.id)) {
    openThread(prev.provider, prev.id, { preserveSys: false });
  } else {
    showOverview();
  }
};

function renderProviderPickGrid(container, selectedId) {
  container.innerHTML = PROV_ORDER.map((pid) => {
    const p = PROV[pid];
    const act = pid === selectedId;
    return `
      <button type="button" class="prov-pick-btn${act ? " active" : ""}" data-pick-prov="${pid}">
        ${aiImg(pid)}
        <span class="prov-pick-name">${esc(p.name)}</span>
      </button>`;
  }).join("");
}

let exportCtx = null;

function openExportModal(provider, cid, title) {
  exportCtx = { provider, cid, title: title || cid, preset: "balanced", lastUrl: null, pending: false };
  $("#exportChatPill").innerHTML = `${aiImg(provider)}<span class="chat-pill-title">${esc(exportCtx.title)}</span><span class="chat-pill-prov">${esc(PROV[provider]?.name || provider)}</span>`;
  $$(".preset-card", $("#exportPresetGrid")).forEach((b) => {
    b.classList.toggle("active", b.dataset.packPreset === "balanced");
  });
  $("#exportIncludeTools").checked = true;
  $("#exportResult").classList.add("hidden");
  $("#exportResult").innerHTML = "";
  const btn = $("#exportApplyBtn");
  btn.disabled = false;
  btn.innerHTML = `${ico("download")}<span>${esc(t("export_btn"))}</span>`;
  openModal("exportModal");
}

$("#exportPresetGrid").addEventListener("click", (ev) => {
  const card = ev.target.closest(".preset-card");
  if (!card || !exportCtx || exportCtx.pending) return;
  exportCtx.preset = card.dataset.packPreset;
  $$(".preset-card", $("#exportPresetGrid")).forEach((b) => {
    b.classList.toggle("active", b === card);
  });
});

async function triggerDownload(url, filename) {
  const token = url.replace(/^k1tty-export:/, "");
  return window.K1ttyDesktop.saveExport(token);
}

$("#exportApplyBtn").onclick = async () => {
  const ctx = exportCtx;
  if (!ctx || ctx.pending) return;
  ctx.pending = true;
  const btn = $("#exportApplyBtn");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("exporting"))}</span>`;
  startLoad();
  try {
    const data = await window.K1ttyDesktop.exportPack({
      provider: ctx.provider,
      cid: ctx.cid,
      preset: ctx.preset,
      include_tools: $("#exportIncludeTools").checked,
    });
    if (exportCtx !== ctx) return;
    const st = data.stats || {};
    const dlUrl = `k1tty-export:${data.token}`;
    ctx.lastUrl = dlUrl;
    const resEl = $("#exportResult");
    resEl.innerHTML = `
      <div class="pack-result-head">
        ${ico("check-circle")}
        <span>${esc(t("export_ready"))}</span>
        <span class="spacer"></span>
        <a class="btn sm" href="${dlUrl}" download="${esc(data.filename)}">${ico("download")}<span>${esc(t("download_again"))}</span></a>
      </div>
      <div class="pack-result-stats">
        <span>${fmtSize(st.raw_bytes)} -> ${fmtSize(st.packed_bytes)}</span>
        <span class="pack-ratio">-${st.ratio_pct ?? 0}%</span>
        <span>${st.entries ?? 0} ${esc(t("pack_entries"))}</span>
        <span>${st.elapsed_ms ?? 0} ${esc(t("pack_time"))}</span>
      </div>`;
    resEl.classList.remove("hidden");
    await triggerDownload(dlUrl, data.filename);
  } catch (e) {
    toast(e.message, "err");
  } finally {
    ctx.pending = false;
    stopLoad();
    if (exportCtx === ctx) {
      btn.disabled = false;
      btn.innerHTML = `${ico("download")}<span>${esc(t("export_btn"))}</span>`;
    }
  }
};

let convertCtx = null;

function openConvertModal(provider, cid, title) {
  const defaultDst = PROV_ORDER.find((p) => p !== provider && STATE.providers[p]?.available)
    || PROV_ORDER.find((p) => p !== provider)
    || provider;
  convertCtx = { provider, cid, title: title || cid, dst: defaultDst, pending: false };
  $("#convertChatPill").innerHTML = `${aiImg(provider)}<span class="chat-pill-title">${esc(convertCtx.title)}</span><span class="chat-pill-prov">${esc(PROV[provider]?.name || provider)}</span>`;
  renderProviderPickGrid($("#convertTargetGrid"), defaultDst);
  $("#convertTitleInput").value = convertCtx.title;
  $("#convertIncludeTools").checked = false;
  const btn = $("#convertApplyBtn");
  btn.disabled = false;
  btn.innerHTML = `${ico("repeat")}<span>${esc(t("convert_btn"))}</span>`;
  openModal("convertModal");
}

$("#convertTargetGrid").addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-pick-prov]");
  if (!b || !convertCtx) return;
  convertCtx.dst = b.dataset.pickProv;
  $$("[data-pick-prov]", $("#convertTargetGrid")).forEach((x) => {
    x.classList.toggle("active", x === b);
  });
});

$("#convertApplyBtn").onclick = async () => {
  if (!convertCtx || convertCtx.pending) return;
  const context = convertCtx;
  if (!guardNotRunning(context.dst)) return;
  context.pending = true;
  const btn = $("#convertApplyBtn");
  btn.disabled = true;
  btn.innerHTML = `${ico("loader", "spin")}<span>${esc(t("converting"))}</span>`;
  try {
    const r = await rpc("convert_chat", context.provider, {
      cid: context.cid,
      dst_provider: context.dst,
      title: $("#convertTitleInput").value.trim(),
      include_tools: $("#convertIncludeTools").checked,
    });
    const job = await waitJob(r.job_id);
    const res = job.result || {};
    context.pending = false;
    if (convertCtx === context) closeModal("convertModal", { force: true });
    toast(t("toast_converted", { prov: PROV[res.provider]?.name || context.dst }), "ok");
    if (res.provider && res.cid) {
      invalidateThreadCache(res.provider, res.cid);
      const pRefresh = refreshAll(false, { silent: true });
      await openThread(res.provider, res.cid, { preserveSys: false });
      pRefresh.catch(() => {});
    } else {
      refreshAll(false, { silent: true }).catch(() => {});
    }
  } catch (e) {
    toast(e.message, "err");
  } finally {
    context.pending = false;
    if (convertCtx === context) {
      btn.disabled = false;
      btn.innerHTML = `${ico("repeat")}<span>${esc(t("convert_btn"))}</span>`;
    }
  }
};

let importCtx = null;

function showImportError(error) {
  const raw = error ? String(error.message || error) : "";
  const message = localizeBackendText(raw);
  $("#importErrorDetails").textContent = message;
  $("#importError").classList.toggle("hidden", !message);
}

function setImportPending(context, pending) {
  context.pending = pending;
  if (context !== importCtx) return;
  for (const input of $$("#importTargetGrid button, #importDropZone, #importFileInput, #importTitleInput, #importIncludeTools")) {
    input.disabled = pending;
  }
  const btn = $("#importApplyBtn");
  btn.disabled = pending || !context.bytes;
  btn.setAttribute("aria-busy", String(pending));
  btn.innerHTML = pending
    ? `${ico("loader", "spin")}<span>${esc(t("importing"))}</span>`
    : `${ico("upload")}<span>${esc(t("import_btn"))}</span>`;
}

function openImportModal() {
  const defaultDst = (STATE.active && !STATE.active.readonlyBackup ? STATE.active.provider : null)
    || PROV_ORDER.find((p) => STATE.providers[p]?.available)
    || "antigravity";
  importCtx = { file: null, bytes: null, info: null, dst: defaultDst, request: 0, pending: false };
  $("#importFileInput").value = "";
  $("#importDropTitle").textContent = t("drop_k1tty_hint");
  $("#importDropTitle").title = "";
  $("#importDropMeta").textContent = "";
  $("#importInspectCard").classList.add("hidden");
  $("#importInspectCard").innerHTML = "";
  renderProviderPickGrid($("#importTargetGrid"), defaultDst);
  $("#importTitleInput").value = "";
  $("#importIncludeTools").checked = true;
  showImportError(null);
  setImportPending(importCtx, false);
  openModal("importModal");
}

async function handleImportFile(file) {
  if (!file || !importCtx || importCtx.pending) return;
  const context = importCtx;
  const request = ++context.request;
  const current = () => importCtx === context && context.request === request;
  context.file = file;
  context.bytes = null;
  context.info = null;
  showImportError(null);
  $("#importInspectCard").classList.add("hidden");
  $("#importDropTitle").textContent = file.name;
  $("#importDropTitle").title = file.name;
  $("#importDropMeta").textContent = `${fmtSize(file.size)} · ${t("inspecting")}`;
  $("#importApplyBtn").disabled = true;
  startLoad();
  try {
    const buf = await file.arrayBuffer();
    if (!current()) return;
    const data = await window.K1ttyDesktop.inspectPack(buf);
    if (!current()) return;
    context.bytes = data.token;
    const info = data.info;
    context.info = info;
    $("#importDropMeta").textContent = `${fmtSize(file.size)} · .k1tty v${info.version}`;
    const srcProv = info.source_provider;
    if (srcProv && PROV[srcProv]) {
      context.dst = srcProv;
      renderProviderPickGrid($("#importTargetGrid"), srcProv);
    }
    $("#importTitleInput").value = info.title || file.name.replace(/\.k1tty$/i, "");
    $("#importIncludeTools").checked = info.include_tools !== false;

    const card = $("#importInspectCard");
    card.innerHTML = `
      <div class="pack-result-head">
        ${srcProv && PROV[srcProv] ? aiImg(srcProv) : ico("package")}
        <span class="chat-pill-title">${esc(info.title || file.name)}</span>
        <span class="mono-tag">${esc(info.preset)}</span>
      </div>
      <div class="pack-result-stats">
        <span>${info.entry_count} ${esc(t("pack_entries"))}</span>
        <span>${fmtSize(info.packed_bytes)} / ${fmtSize(info.raw_bytes)}</span>
        <span class="pack-ratio">-${info.ratio_pct}%</span>
      </div>`;
    card.classList.remove("hidden");
    $("#importApplyBtn").disabled = false;
  } catch (e) {
    if (!current()) return;
    context.bytes = null;
    context.info = null;
    $("#importDropMeta").textContent = "";
    $("#importInspectCard").classList.add("hidden");
    showImportError(e);
  } finally {
    stopLoad();
  }
}

$("#importDropZone").onclick = () => $("#importFileInput").click();
$("#importFileInput").addEventListener("change", (ev) => {
  const f = ev.target.files?.[0];
  if (f) handleImportFile(f);
});
$("#importDropZone").addEventListener("dragover", (ev) => {
  ev.preventDefault();
  $("#importDropZone").classList.add("drag-over");
});
$("#importDropZone").addEventListener("dragleave", () => {
  $("#importDropZone").classList.remove("drag-over");
});
$("#importDropZone").addEventListener("drop", (ev) => {
  ev.preventDefault();
  $("#importDropZone").classList.remove("drag-over");
  const f = ev.dataTransfer?.files?.[0];
  if (f) handleImportFile(f);
});

$("#importTargetGrid").addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-pick-prov]");
  if (!b || !importCtx || importCtx.pending) return;
  importCtx.dst = b.dataset.pickProv;
  showImportError(null);
  $$("[data-pick-prov]", $("#importTargetGrid")).forEach((x) => {
    x.classList.toggle("active", x === b);
  });
});

$("#importApplyBtn").onclick = async () => {
  if (!importCtx || !importCtx.bytes || importCtx.pending) return;
  const context = importCtx;
  if (!guardNotRunning(context.dst)) return;
  showImportError(null);
  setImportPending(context, true);
  let res;
  startLoad();
  try {
    const data = await window.K1ttyDesktop.importPack(
      context.bytes,
      context.dst,
      $("#importTitleInput").value.trim(),
      $("#importIncludeTools").checked,
    );
    res = data.result || {};
    context.bytes = null;
  } catch (e) {
    if (importCtx === context) showImportError(e);
    else toast(e.message || String(e), "err");
  } finally {
    stopLoad();
    setImportPending(context, false);
  }
  if (!res) return;
  if (importCtx === context) closeModal("importModal", { force: true });
  toast(t("toast_imported", { prov: PROV[res.provider]?.name || context.dst }), "ok");
  try {
    if (res.provider && res.cid) {
      invalidateThreadCache(res.provider, res.cid);
    }
    const pRefresh = refreshAll(false, { silent: true });
    if (importCtx === context && res.provider && res.cid) {
      await openThread(res.provider, res.cid, { preserveSys: false });
    }
    pRefresh.catch(() => {});
  } catch (e) {
    toast(e.message || String(e), "err");
  }
};

const GEN_DEFAULT_PROMPT =
  "You are a realistic dialogue generator for a local AI conversation history editor.\n" +
  "Write a natural, coherent, multi-turn conversation between a user and an AI assistant that faithfully matches the user's scenario, tone, depth, and goals.\n" +
  "Keep replies authentic, well-structured, and consistent across turns.";

const GEN_FALLBACK_CATALOGS = {
  openrouter: [
    { id: "openrouter/free", name: "OpenRouter: Free Models Router", is_free: true, context_length: 200000 },
    { id: "deepseek/deepseek-chat-v3-0324:free", name: "DeepSeek V3 0324 (free)", is_free: true, context_length: 163840 },
    { id: "qwen/qwen3-coder:free", name: "Qwen3 Coder (free)", is_free: true, context_length: 262144 },
    { id: "meta-llama/llama-3.3-70b-instruct:free", name: "Llama 3.3 70B Instruct (free)", is_free: true, context_length: 131072 },
    { id: "google/gemini-2.0-flash-exp:free", name: "Gemini 2.0 Flash Exp (free)", is_free: true, context_length: 1048576 },
    { id: "mistralai/mistral-small-3.1-24b-instruct:free", name: "Mistral Small 3.1 24B (free)", is_free: true, context_length: 128000 },
  ],
  deepseek: [
    { id: "deepseek-flash", name: "deepseek-flash", is_free: false, context_length: 131072 },
    { id: "deepseek-v4-pro", name: "deepseek-v4-pro", is_free: false, context_length: 131072 },
    { id: "deepseek-chat", name: "deepseek-chat", is_free: false, context_length: 131072 },
    { id: "deepseek-reasoner", name: "deepseek-reasoner", is_free: false, context_length: 131072 },
  ],
  custom: [
    { id: "qwen3:8b", name: "qwen3:8b", is_free: true, context_length: null },
    { id: "llama3.1:8b", name: "llama3.1:8b", is_free: true, context_length: null },
  ],
};

let genCtx = null;

function genClearTimer() {
  if (genCtx?.timerId) {
    clearInterval(genCtx.timerId);
    genCtx.timerId = null;
  }
}

function genSetError(elId, detailsId, err) {
  const box = $(`#${elId}`);
  const det = $(`#${detailsId}`);
  if (!box || !det) return;
  if (!err) {
    box.classList.add("hidden");
    det.textContent = "";
    return;
  }
  det.textContent = localizeBackendText(err instanceof Error ? err.message : String(err));
  box.classList.remove("hidden");
}

function genProviderName(prov) {
  if (prov === "openrouter") return "OpenRouter";
  if (prov === "deepseek") return "DeepSeek";
  return t("gen_prov_custom");
}

function genIsLocalUrl(url) {
  const lower = String(url || "").trim().toLowerCase();
  return (
    lower.includes("://localhost") ||
    lower.includes("://127.0.0.1") ||
    lower.includes("://0.0.0.0") ||
    lower.includes("://[::1]")
  );
}

function genDefaultPrompt() {
  return (genCtx?.config?.default_generator_prompt || GEN_DEFAULT_PROMPT).trim();
}

function genNormalizeCatalog(catalog, models, provider) {
  if (Array.isArray(catalog) && catalog.length) {
    return catalog
      .filter((m) => m && m.id)
      .map((m) => ({
        id: String(m.id),
        name: String(m.name || m.id),
        is_free: !!m.is_free || String(m.id) === "openrouter/free" || String(m.id).endsWith(":free"),
        context_length: m.context_length || null,
      }));
  }
  if (Array.isArray(models) && models.length) {
    return models.map((id) => ({
      id: String(id),
      name: String(id),
      is_free: String(id) === "openrouter/free" || String(id).endsWith(":free"),
      context_length: null,
    }));
  }
  return (GEN_FALLBACK_CATALOGS[provider] || GEN_FALLBACK_CATALOGS.openrouter).map((m) => ({ ...m }));
}

function genActiveProfile(prov) {
  const p = prov || genCtx?.provider || "openrouter";
  return genCtx?.config?.providers?.[p] || null;
}

function genFormatCtx(len) {
  if (!len || !Number.isFinite(len)) return "";
  if (len >= 1000000) return `${Math.round(len / 104857.6) / 10}M`;
  if (len >= 1000) return `${Math.round(len / 1024)}K`;
  return String(len);
}

function genSetDropdownOpen(open) {
  const dd = $("#genModelDropdown");
  const btn = $("#genModelDropBtn");
  if (!dd) return;
  if (genCtx) genCtx.dropdownOpen = !!open;
  dd.classList.toggle("hidden", !open);
  if (btn) btn.setAttribute("aria-expanded", open ? "true" : "false");
  if (open) genRenderModelsDropdown();
}

function genRenderModelsDropdown() {
  const dd = $("#genModelDropdown");
  if (!dd || !genCtx) return;
  const isOR = genCtx.provider === "openrouter";
  let list = Array.isArray(genCtx.catalog) ? genCtx.catalog : [];
  if (isOR && genCtx.freeOnly) {
    const onlyFree = list.filter((m) => m.is_free);
    if (onlyFree.length) list = onlyFree;
  }
  const q = genCtx.modelSearchDirty ? ($("#genModelInput")?.value || "").trim().toLowerCase() : "";
  if (q) {
    list = list.filter((m) => m.id.toLowerCase().includes(q) || m.name.toLowerCase().includes(q));
  }
  if (!list.length) {
    dd.innerHTML = `<div class="gen-model-empty">${esc(t("gen_model_empty"))}</div>`;
    return;
  }
  const visible = list.slice(0, 160);
  dd.innerHTML = visible
    .map((m) => {
      const selected = m.id === genCtx.model ? " selected" : "";
      const freePill = m.is_free ? '<span class="gen-model-free">FREE</span>' : "";
      const ctxStr = genFormatCtx(m.context_length);
      const ctxBadge = ctxStr ? `<span class="gen-model-ctx">${esc(ctxStr)}</span>` : "";
      const showSub = m.name && m.name !== m.id;
      return `
        <button type="button" class="gen-model-opt${selected}" role="option" aria-selected="${selected ? "true" : "false"}" data-gen-model-id="${esc(m.id)}">
          <span class="gen-model-opt-main">
            <span class="gen-model-opt-id">${esc(m.id)}</span>
            ${showSub ? `<span class="gen-model-opt-sub">${esc(m.name)}</span>` : ""}
          </span>
          <span class="gen-model-opt-meta">${freePill}${ctxBadge}</span>
        </button>`;
    })
    .join("");
}

function genApplyProfileToState(prov, config) {
  if (!genCtx) return;
  const prof = config?.providers?.[prov];
  genCtx.provider = prov;
  genCtx.catalog = genNormalizeCatalog(prof?.model_catalog, prof?.models, prov);
  genCtx.freeOnly = prof?.free_only ?? prov === "openrouter";
  genCtx.baseUrl = prof?.base_url || (prov === "openrouter" ? "https://openrouter.ai/api/v1" : prov === "deepseek" ? "https://api.deepseek.com" : "http://localhost:11434/v1");
  genCtx.model = prof?.model || genCtx.catalog[0]?.id || "";
  genCtx.modelSearchDirty = false;
  if ($("#genModelInput")) $("#genModelInput").value = genCtx.model;
  if ($("#genBaseUrlInput")) $("#genBaseUrlInput").value = genCtx.baseUrl;
  const hasKey = !!prof?.has_key;
  const keyOpt = prov === "custom" && genIsLocalUrl(genCtx.baseUrl);
  genCtx.keyEditorOpen = prov === "custom" || (!hasKey && !keyOpt);
}

let genSaveDraftTimer = 0;
let genDraftsCache = [];

function genUpdateResumeBar() {
  const bar = $("#genResumeBar");
  const titleEl = $("#genResumeTitle");
  if (!bar) return;
  const hasDoc = !!(genCtx?.doc && Array.isArray(genCtx.doc.entries) && genCtx.doc.entries.length);
  bar.classList.toggle("hidden", !hasDoc);
  if (hasDoc && titleEl) {
    titleEl.textContent = $("#genPreviewTitleInput")?.value.trim() || genCtx.doc?.meta?.title || "Generated dialogue";
  }
}

function genSyncDraftsBadge() {
  const badge = $("#genDraftsCount");
  if (!badge) return;
  const count = Array.isArray(genDraftsCache) ? genDraftsCache.length : 0;
  badge.textContent = String(count);
  badge.classList.toggle("hidden", count <= 0);
}

function genRenderDraftsList() {
  const listEl = $("#genDraftsList");
  if (!listEl) return;
  if (!Array.isArray(genDraftsCache) || !genDraftsCache.length) {
    listEl.innerHTML = `<div class="gen-drafts-empty">${esc(t("gen_drafts_empty"))}</div>`;
    return;
  }
  listEl.innerHTML = genDraftsCache.map((d) => {
    const id = esc(d.id || "");
    const title = esc(d.title || "Generated dialogue");
    const turns = d.stats?.turns || 0;
    const msgs = d.stats?.total || 0;
    const metaParts = [];
    if (d.provider) metaParts.push(genProviderName(d.provider));
    if (d.model) metaParts.push(d.model);
    if (turns) metaParts.push(t("gen_stat_turns", { n: turns }));
    else if (msgs) metaParts.push(t("gen_stat_msgs", { n: msgs }));
    const tsRaw = d.updated_at || d.created_at || "";
    if (tsRaw) metaParts.push(fmtTime(tsRaw));
    const topic = String(d.topic || "").trim();
    return `
      <div class="gen-draft-card" data-draft-id="${id}">
        <div class="gen-draft-main">
          <div class="gen-draft-title">${title}</div>
          <div class="gen-draft-meta">${metaParts.map((m) => `<span>${esc(m)}</span>`).join("<span>·</span>")}</div>
          ${topic ? `<div class="gen-draft-topic">${esc(topic)}</div>` : ""}
        </div>
        <div class="gen-draft-actions">
          <button type="button" class="btn sm primary" data-draft-open="${id}">${esc(t("gen_draft_open"))}</button>
          <button type="button" class="btn sm ghost" data-draft-del="${id}" title="${esc(t("delete"))}">${ico("trash")}</button>
        </div>
      </div>`;
  }).join("");
}

async function genRefreshDraftsList() {
  try {
    const res = await rpc("generator_drafts", "all", {});
    genDraftsCache = Array.isArray(res?.drafts) ? res.drafts : [];
    genSyncDraftsBadge();
    if (genCtx?.stage === "drafts") genRenderDraftsList();
  } catch {}
}

function genScheduleDraftSave() {
  if (!genCtx?.doc || !Array.isArray(genCtx.doc.entries) || !genCtx.doc.entries.length) return;
  clearTimeout(genSaveDraftTimer);
  const ctxSnap = genCtx;
  const titleVal = $("#genPreviewTitleInput")?.value.trim() || ctxSnap.doc?.meta?.title || "";
  genSaveDraftTimer = setTimeout(() => {
    if (!ctxSnap.doc) return;
    rpc("generator_save_draft", "all", {
      id: ctxSnap.draftId || undefined,
      title: titleVal,
      topic: ($("#genTopicInput")?.value || ctxSnap.topic || "").trim(),
      provider: ctxSnap.provider,
      model: ctxSnap.model,
      effort: ctxSnap.effort,
      doc: ctxSnap.doc,
    }).then((res) => {
      if (ctxSnap === genCtx && res?.id) ctxSnap.draftId = res.id;
      genRefreshDraftsList();
    }).catch(() => {});
  }, 260);
}

async function genOpenDraft(id) {
  if (!id || !genCtx || genCtx.busy) return;
  try {
    const res = await rpc("generator_load_draft", "all", { id });
    const d = res?.draft;
    if (!d?.doc || !genCtx) return;
    genCtx.draftId = d.id || id;
    genCtx.doc = d.doc;
    genCtx.stats = d.stats || null;
    genCtx.topic = d.topic || "";
    if (d.provider) genCtx.provider = d.provider;
    if (d.model) genCtx.model = d.model;
    if (d.effort) genCtx.effort = d.effort;
    genCtx.editingIdx = -1;
    genCtx.stage = "preview";
    $("#genPreviewTitleInput").value = d.title || d.doc?.meta?.title || "";
    genSyncTargetGrids();
    genSyncApiUI();
    genSyncControls();
    genRenderPreview();
    genSyncStepUI();
  } catch (e) {
    toast(e?.message || String(e), "err");
  }
}

async function genDeleteDraft(id) {
  if (!id) return;
  try {
    await rpc("generator_delete_draft", "all", { id });
    if (genCtx?.draftId === id) {
      genCtx.draftId = null;
    }
    genDraftsCache = genDraftsCache.filter((d) => d.id !== id);
    genSyncDraftsBadge();
    genRenderDraftsList();
    toast(t("gen_draft_deleted"), "ok");
  } catch (e) {
    toast(e?.message || String(e), "err");
  }
}

function genSyncStepUI() {
  if (!genCtx) return;
  const stage = genCtx.stage;
  const hasDoc = !!(genCtx.doc && Array.isArray(genCtx.doc.entries) && genCtx.doc.entries.length);
  const isLoading = stage === "loading";
  $("#genStageConfig")?.classList.toggle("hidden", stage !== "config");
  $("#genStageLoading")?.classList.toggle("hidden", !isLoading);
  $("#genStagePreview")?.classList.toggle("hidden", stage !== "preview");
  $("#genStageDrafts")?.classList.toggle("hidden", stage !== "drafts");
  $("#genFootConfig")?.classList.toggle("hidden", stage === "preview" || stage === "drafts");
  $("#genFootPreview")?.classList.toggle("hidden", stage !== "preview");
  const draftsBtn = $("#genDraftsBtn");
  if (draftsBtn) {
    const draftsActive = stage === "drafts";
    draftsBtn.classList.toggle("active", draftsActive);
    draftsBtn.setAttribute("aria-selected", draftsActive ? "true" : "false");
    draftsBtn.disabled = genCtx.busy || isLoading;
  }
  $$("[data-gen-step]", $("#genStepsPill")).forEach((el) => {
    const step = Number(el.dataset.genStep);
    const active = (stage === "preview" && step === 2) || ((stage === "config" || isLoading) && step === 1);
    el.classList.toggle("active", active);
    el.setAttribute("aria-selected", active ? "true" : "false");
    el.disabled = isLoading || (step === 2 && !hasDoc);
  });
  const runBtn = $("#genRunBtn");
  if (runBtn) {
    runBtn.classList.toggle("hidden", isLoading);
    runBtn.disabled = genCtx.busy || isLoading;
  }
  genUpdateResumeBar();
}

function genSyncApiUI() {
  if (!genCtx) return;
  const prov = genCtx.provider || "openrouter";
  const prof = genActiveProfile(prov);
  const hasKey = !!prof?.has_key;
  const keyOpt = prov === "custom" && genIsLocalUrl($("#genBaseUrlInput")?.value || genCtx.baseUrl);
  const lbl = $("#genApiLabel");
  const mask = $("#genKeyMask");
  const editor = $("#genApiEditor");
  const editBtn = $("#genEditKeyBtn");
  const clearBtn = $("#genClearKeyBtn");
  const baseRow = $("#genBaseUrlRow");
  const hint = $("#genApiHint");

  $$("[data-api-prov]", $("#genProviderSeg")).forEach((b) => {
    const on = b.dataset.apiProv === prov;
    b.classList.toggle("active", on);
    b.setAttribute("aria-checked", on ? "true" : "false");
  });

  if (lbl) {
    lbl.textContent = prov === "openrouter"
      ? `OpenRouter ${t("gen_api_key_lbl")}`
      : prov === "deepseek"
        ? `DeepSeek ${t("gen_api_key_lbl")}`
        : `Base URL · ${t("gen_api_key_lbl")}`;
  }
  if (mask) {
    if (hasKey) {
      mask.textContent = prof?.from_env
        ? `${prof.key_masked} (${t("gen_key_env", { env: prof.env_var || "ENV" })})`
        : (prof?.key_masked || "sk-••••");
    } else if (keyOpt) {
      mask.textContent = t("gen_key_optional");
    } else {
      mask.textContent = t("gen_key_missing");
    }
  }
  if (baseRow) baseRow.classList.toggle("hidden", prov !== "custom");
  const open = (!hasKey && !keyOpt) || !!genCtx.keyEditorOpen;
  if (editor) editor.classList.toggle("hidden", !open);
  if (editBtn) editBtn.textContent = t(open ? "gen_close_key" : "gen_edit_key");
  if (clearBtn) clearBtn.classList.toggle("hidden", !hasKey || !!prof?.from_env);
  if (hint) {
    if (prov === "openrouter") {
      hint.innerHTML = `${esc(t("gen_hint_openrouter"))} <a href="https://openrouter.ai/keys" target="_blank" rel="noopener">openrouter.ai/keys</a>`;
    } else if (prov === "deepseek") {
      hint.innerHTML = `${esc(t("gen_hint_deepseek"))} <a href="https://platform.deepseek.com/api_keys" target="_blank" rel="noopener">platform.deepseek.com</a>`;
    } else {
      hint.textContent = t("gen_hint_custom");
    }
  }

  const freeBtn = $("#genFreeOnlyBtn");
  if (freeBtn) {
    const showFree = prov === "openrouter";
    freeBtn.classList.toggle("hidden", !showFree);
    if (showFree) {
      const freeCount = (genCtx.catalog || []).filter((m) => m.is_free).length;
      freeBtn.classList.toggle("active", !!genCtx.freeOnly);
      freeBtn.setAttribute("aria-pressed", genCtx.freeOnly ? "true" : "false");
      freeBtn.textContent = freeCount > 0 ? t("gen_free_only_count", { n: freeCount }) : t("gen_free_only_btn");
    }
  }
}

function genBuildContractPreview() {
  if (!genCtx) return "";
  const length = genCtx.length || "medium";
  const turns = Math.max(1, Math.min(30, Number(genCtx.customTurns || $("#genCustomTurnsInput")?.value || 6) || 6));
  const turnsLine =
    length === "short"
      ? "short conversation (3 to 4 exchanges)"
      : length === "long"
        ? "detailed conversation (9 to 12 exchanges)"
        : length === "custom"
          ? `about ${turns} user-assistant exchanges`
          : "medium conversation (5 to 7 exchanges)";
  const lang = genCtx.language || "auto";
  const langLine = lang === "auto" ? "match scenario prompt language" : lang;
  const folderPath = ($("#genFolderInput")?.value || "").trim() || "...";
  const ctxLine = genCtx.useFolder
    ? `workspace directory = ${folderPath}`
    : "pure topical chat (no local filesystem)";
  const toolsLine = genCtx.includeTools
    ? "include thinking + paired tool_use / tool_result entries"
    : "ONLY user and assistant entries";
  return [
    `1. Length: ${turnsLine}`,
    `2. Language: ${langLine}`,
    `3. Context: ${ctxLine}`,
    `4. Steps: ${toolsLine}`,
    `5. Raw JSON only (no markdown fences, no extra prose):`,
    `{`,
    `  "title": "Short descriptive chat title",`,
    `  "entries": [`,
    `    {"kind": "user", "text": "..."},`,
    `    {"kind": "assistant", "text": "..."}`,
    `  ]`,
    `}`,
  ].join("\n");
}

function genUpdatePromptState() {
  const pre = $("#genJsonContractPreview");
  if (pre) pre.textContent = genBuildContractPreview();
  const ta = $("#genSystemTemplateInput");
  const badge = $("#genCustomPromptBadge");
  if (ta && badge) {
    const val = ta.value.trim();
    const def = genDefaultPrompt();
    badge.classList.toggle("hidden", !val || val === def);
  }
}

function genSyncControls() {
  if (!genCtx) return;
  $$("[data-effort]", $("#genEffortSeg")).forEach((b) => {
    const on = b.dataset.effort === genCtx.effort;
    b.classList.toggle("active", on);
    b.setAttribute("aria-checked", on ? "true" : "false");
  });
  const tempRange = $("#genTempRange");
  const tempVal = $("#genTempVal");
  const tempNum = Number.isFinite(genCtx.temperature) ? genCtx.temperature : 0.7;
  if (tempRange) {
    tempRange.value = String(tempNum);
    tempRange.style.setProperty("--range-pct", ((tempNum / 1.4) * 100).toFixed(2) + "%");
  }
  if (tempVal) tempVal.textContent = tempNum.toFixed(1);
  $$("[data-folder-mode]", $("#genFolderModeSeg")).forEach((b) => {
    const on = (b.dataset.folderMode === "folder") === genCtx.useFolder;
    b.classList.toggle("active", on);
    b.setAttribute("aria-checked", on ? "true" : "false");
  });
  $("#genFolderBody")?.classList.toggle("hidden", !genCtx.useFolder);
  $$("[data-length]", $("#genLengthSeg")).forEach((b) => {
    const on = b.dataset.length === genCtx.length;
    b.classList.toggle("active", on);
    b.setAttribute("aria-checked", on ? "true" : "false");
  });
  $("#genCustomTurnsWrap")?.classList.toggle("hidden", genCtx.length !== "custom");
  const toolsInp = $("#genIncludeToolsToggle");
  if (toolsInp) toolsInp.checked = !!genCtx.includeTools;
  const prevTools = $("#genPreviewIncludeTools");
  if (prevTools) prevTools.checked = !!genCtx.includeTools;
  const saveLbl = $("#genSaveBtnLabel");
  if (saveLbl) {
    saveLbl.textContent = t("gen_save_btn", { prov: PROV[genCtx.target]?.name || genCtx.target });
  }
  genUpdatePromptState();
}

function genSyncTargetGrids() {
  if (!genCtx) return;
  const g1 = $("#genTargetGrid");
  const g2 = $("#genPreviewTargetGrid");
  if (g1) renderProviderPickGrid(g1, genCtx.target);
  if (g2) renderProviderPickGrid(g2, genCtx.target);
  const saveLbl = $("#genSaveBtnLabel");
  if (saveLbl) {
    saveLbl.textContent = t("gen_save_btn", { prov: PROV[genCtx.target]?.name || genCtx.target });
  }
}

function genEntryRoleInfo(entry) {
  const k = entry.kind || "assistant";
  const s = entry.subtype || "";
  if (k === "user") return { cls: "role-user", label: t("gen_role_user") };
  if (k === "assistant") return { cls: "role-assistant", label: t("gen_role_assistant") };
  if (k === "system") return { cls: "role-system", label: t("gen_role_system") };
  if (k === "tool" && s === "thinking") return { cls: "role-tool", label: t("gen_role_thinking") };
  if (k === "tool" && (s === "tool_use" || s === "tool_call")) {
    return { cls: "role-tool", label: t("gen_role_tool_use", { name: entry.tool || "tool" }) };
  }
  if (k === "tool") {
    return { cls: "role-tool", label: t("gen_role_tool_result", { name: entry.tool || "tool" }) };
  }
  return { cls: "role-tool", label: k };
}

function genRecomputeStats() {
  if (!genCtx?.doc?.entries) return;
  const entries = genCtx.doc.entries;
  let userCount = 0;
  let assistantCount = 0;
  let toolCount = 0;
  let thinkingCount = 0;
  let chars = 0;
  for (const e of entries) {
    chars += String(e.text || "").length;
    if (e.kind === "user") userCount += 1;
    else if (e.kind === "assistant") assistantCount += 1;
    else if (e.kind === "tool" && e.subtype === "thinking") thinkingCount += 1;
    else if (e.kind === "tool") toolCount += 1;
  }
  genCtx.stats = {
    total: entries.length,
    turns: Math.max(userCount, assistantCount),
    user_count: userCount,
    assistant_count: assistantCount,
    tool_count: toolCount,
    thinking_count: thinkingCount,
    est_tokens: Math.max(1, Math.floor(chars / 4)),
  };
}

function genRenderPreview() {
  if (!genCtx?.doc) return;
  genRecomputeStats();
  const st = genCtx.stats || {};
  const statsEl = $("#genPreviewStats");
  if (statsEl) {
    const chips = [
      t("gen_stat_turns", { n: st.turns || 0 }),
      t("gen_stat_msgs", { n: st.total || 0 }),
    ];
    if (st.tool_count > 0) chips.push(t("gen_stat_tools", { n: st.tool_count }));
    if (st.thinking_count > 0) chips.push(t("gen_stat_thinking", { n: st.thinking_count }));
    chips.push(`~${st.est_tokens || 1} ${t("tok_unit")}`);
    if (genCtx.model) chips.push(`${genCtx.model} · ${genCtx.effort}`);
    statsEl.innerHTML = chips.map((c) => `<span class="gen-stat-chip">${esc(c)}</span>`).join("");
  }
  const listEl = $("#genPreviewList");
  if (!listEl) return;
  const entries = genCtx.doc.entries || [];
  listEl.innerHTML = entries.map((entry, idx) => {
    const role = genEntryRoleInfo(entry);
    const isEditing = genCtx.editingIdx === idx;
    return `
      <div class="gen-msg-card ${role.cls}" data-gen-idx="${idx}">
        <div class="gen-msg-head">
          <span class="gen-msg-role">${esc(role.label)}</span>
          <div class="gen-msg-actions">
            <button type="button" class="btn xs ghost" data-gen-edit="${idx}" title="${esc(t("edit"))}">${ico("edit")}</button>
            <button type="button" class="btn xs ghost" data-gen-del="${idx}" title="${esc(t("delete"))}">${ico("trash")}</button>
          </div>
        </div>
        ${isEditing ? `
          <div class="gen-msg-editor">
            <textarea class="textarea textarea-sm" rows="4" data-gen-edit-ta="${idx}" spellcheck="false">${esc(entry.text || "")}</textarea>
            <div class="gen-msg-editor-foot">
              <button type="button" class="btn xs" data-gen-edit-cancel="${idx}">${esc(t("cancel"))}</button>
              <button type="button" class="btn xs primary" data-gen-edit-save="${idx}">${esc(t("save"))}</button>
            </div>
          </div>
        ` : `<div class="gen-msg-text">${esc(entry.text || "")}</div>`}
      </div>`;
  }).join("");
}

async function openGenerateModal() {
  if (genCtx && (genCtx.busy || genCtx.doc)) {
    if (genCtx.stage === "drafts") {
      genCtx.stage = genCtx.doc ? "preview" : "config";
    }
    genSetDropdownOpen(false);
    genSyncTargetGrids();
    genSyncApiUI();
    genSyncControls();
    genSyncStepUI();
    openModal("generateModal");
    genRefreshDraftsList();
    return;
  }
  const defaultDst = (STATE.active && !STATE.active.readonlyBackup ? STATE.active.provider : null)
    || PROV_ORDER.find((p) => STATE.providers[p]?.available)
    || "antigravity";
  genClearTimer();
  genCtx = {
    config: null,
    provider: "openrouter",
    baseUrl: "https://openrouter.ai/api/v1",
    model: "openrouter/free",
    catalog: genNormalizeCatalog(null, null, "openrouter"),
    freeOnly: true,
    modelSearchDirty: false,
    dropdownOpen: false,
    fetchedOpenRouter: false,
    effort: "low",
    temperature: 0.7,
    useFolder: true,
    length: "medium",
    customTurns: 6,
    language: "auto",
    includeTools: true,
    target: defaultDst,
    stage: "config",
    draftId: null,
    topic: "",
    doc: null,
    stats: null,
    usage: null,
    editingIdx: -1,
    busy: false,
    timerId: null,
    startedAt: 0,
    keyEditorOpen: true,
  };
  genSetError("genError", "genErrorDetails", null);
  genSetError("genPreviewError", "genPreviewErrorDetails", null);
  $("#genApiKeyInput").value = "";
  $("#genApiKeyInput").type = "password";
  if ($("#genKeyVisIco")) $("#genKeyVisIco").innerHTML = '<use href="#i-eye"/>';
  $("#genLangSelect").value = "auto";
  if ($("#genModelInput")) $("#genModelInput").value = genCtx.model;
  if ($("#genSystemTemplateInput")) $("#genSystemTemplateInput").value = GEN_DEFAULT_PROMPT;
  genSetDropdownOpen(false);
  genSyncTargetGrids();
  genSyncApiUI();
  genSyncControls();
  genSyncStepUI();
  openModal("generateModal");
  genRefreshDraftsList();
  try {
    const cfg = await rpc("generator_config", "all", {});
    if (!genCtx) return;
    genCtx.config = cfg;
    genCtx.effort = cfg.effort || "low";
    genCtx.temperature = Number.isFinite(cfg.temperature) ? cfg.temperature : 0.7;
    genCtx.useFolder = cfg.use_folder !== false;
    genCtx.includeTools = genCtx.useFolder;
    const activeProv = cfg.provider || "openrouter";
    genApplyProfileToState(activeProv, cfg);
    $("#genFolderInput").value = cfg.folder_path || cfg.default_desktop_dir || "";
    const promptVal = (cfg.custom_generator_prompt || "").trim() || (cfg.default_generator_prompt || GEN_DEFAULT_PROMPT);
    if ($("#genSystemTemplateInput")) $("#genSystemTemplateInput").value = promptVal;
    genSyncApiUI();
    genSyncControls();
    if (activeProv === "openrouter" && (genCtx.catalog?.length || 0) <= 8 && !genCtx.fetchedOpenRouter) {
      genRefreshModels("", { silent: true });
    }
  } catch (e) {
    if (window.K1ttyDesktop || (typeof invoke === "function")) {
      genSetError("genError", "genErrorDetails", e);
    }
  }
}

async function genRefreshModels(overrideKey = "", opts = {}) {
  if (!genCtx || genCtx.busy) return;
  const silent = !!opts.silent;
  const prevModel = genCtx.model;
  if (!silent) genSetError("genError", "genErrorDetails", null);
  const saveBtn = $("#genSaveKeyBtn");
  const refBtn = $("#genRefreshModelsBtn");
  if (saveBtn) saveBtn.disabled = true;
  if (refBtn) refBtn.disabled = true;
  if (!silent) startLoad();
  try {
    const payload = { provider: genCtx.provider };
    if (overrideKey) payload.api_key = overrideKey;
    const baseUrl = ($("#genBaseUrlInput")?.value || "").trim();
    if (genCtx.provider === "custom" && baseUrl) payload.base_url = baseUrl;
    const res = await rpc("generator_models", "all", payload);
    if (!genCtx) return;
    if (res.provider === "openrouter" || genCtx.provider === "openrouter") {
      genCtx.fetchedOpenRouter = true;
    }
    if (res.config) genCtx.config = res.config;
    if (!silent) {
      genCtx.keyEditorOpen = false;
      $("#genApiKeyInput").value = "";
    }
    if ((res.provider || genCtx.provider) === genCtx.provider) {
      const inputVal = $("#genModelInput")?.value?.trim() || "";
      const preserveModel = !!genCtx.busy || (silent && (genCtx.modelSearchDirty || inputVal !== genCtx.model || genCtx.model !== prevModel));
      if (preserveModel) {
        const prof = (res.config || genCtx.config)?.providers?.[genCtx.provider];
        genCtx.catalog = Array.isArray(res.model_catalog) && res.model_catalog.length
          ? genNormalizeCatalog(res.model_catalog, res.models, genCtx.provider)
          : genNormalizeCatalog(prof?.model_catalog, prof?.models, genCtx.provider);
        if (genCtx.dropdownOpen) genRenderModelsDropdown();
      } else {
        genApplyProfileToState(genCtx.provider, res.config || genCtx.config);
        if (Array.isArray(res.model_catalog) && res.model_catalog.length) {
          genCtx.catalog = genNormalizeCatalog(res.model_catalog, res.models, genCtx.provider);
        }
        genSyncApiUI();
        if (genCtx.dropdownOpen) genRenderModelsDropdown();
      }
    }
    if (!silent) {
      toast(t("gen_toast_models_ok", { provider: genProviderName(genCtx.provider), n: (res.models || []).length }), "ok");
    }
  } catch (e) {
    if (!silent) genSetError("genError", "genErrorDetails", e);
  } finally {
    if (!silent) stopLoad();
    if (saveBtn) saveBtn.disabled = !!genCtx?.busy;
    if (refBtn) refBtn.disabled = !!genCtx?.busy;
  }
}

async function runDialogueGenerate() {
  if (!genCtx || genCtx.busy) return;
  genSetError("genError", "genErrorDetails", null);
  genSetError("genPreviewError", "genPreviewErrorDetails", null);
  genSetDropdownOpen(false);
  const prov = genCtx.provider || "openrouter";
  const prof = genActiveProfile(prov);
  const baseUrl = ($("#genBaseUrlInput")?.value || genCtx.baseUrl || "").trim();
  const keyOpt = prov === "custom" && genIsLocalUrl(baseUrl);
  const typedKey = $("#genApiKeyInput")?.value.trim() || "";
  if (!prof?.has_key && !typedKey && !keyOpt) {
    genCtx.keyEditorOpen = true;
    genSyncApiUI();
    genSetError("genError", "genErrorDetails", t("gen_need_key", { provider: genProviderName(prov) }));
    $("#genApiKeyInput")?.focus();
    return;
  }
  const topic = $("#genTopicInput")?.value.trim() || "";
  if (!topic) {
    genCtx.stage = "config";
    genSyncStepUI();
    genSetError("genError", "genErrorDetails", t("gen_need_topic"));
    $("#genTopicInput")?.focus();
    return;
  }
  const model = ($("#genModelInput")?.value || "").trim() || genCtx.model;
  genCtx.model = model;
  genCtx.language = $("#genLangSelect")?.value || "auto";
  genCtx.busy = true;
  genCtx.stage = "loading";
  genCtx.editingIdx = -1;
  genCtx.startedAt = Date.now();
  const titleEl = $("#genLoadingTitle");
  if (titleEl) titleEl.textContent = t("gen_phase_connect");
  const metaEl = $("#genLoadingMeta");
  if (metaEl) {
    metaEl.textContent = t("gen_loading_meta", {
      provider: genProviderName(prov),
      model,
      effort: genCtx.effort,
    });
  }
  const timerEl = $("#genLoadingTimer");
  if (timerEl) timerEl.textContent = "00:00";
  genClearTimer();
  genCtx.timerId = setInterval(() => {
    if (!genCtx) return;
    const sec = Math.floor((Date.now() - genCtx.startedAt) / 1000);
    const m = String(Math.floor(sec / 60)).padStart(2, "0");
    const s = String(sec % 60).padStart(2, "0");
    if (timerEl) timerEl.textContent = `${m}:${s}`;
    if (titleEl) {
      titleEl.textContent = sec < 3 ? t("gen_phase_connect") : sec < 12 ? t("gen_phase_compose") : t("gen_phase_format");
    }
  }, 500);
  genSyncStepUI();
  startLoad();
  try {
    const customTurns = Math.max(1, Math.min(30, Number($("#genCustomTurnsInput")?.value || genCtx.customTurns || 6) || 6));
    const genPrompt = ($("#genSystemTemplateInput")?.value || "").trim();
    const payload = {
      provider: prov,
      model,
      effort: genCtx.effort,
      temperature: Number.isFinite(genCtx.temperature) ? genCtx.temperature : 0.7,
      use_folder: genCtx.useFolder,
      folder_path: $("#genFolderInput")?.value.trim() || "",
      topic,
      length: genCtx.length,
      custom_turns: customTurns,
      language: genCtx.language,
      include_tools: genCtx.includeTools,
      generator_prompt: genPrompt,
      title: $("#genTitleInput")?.value.trim() || "",
      system_prompt: $("#genSysPromptInput")?.value.trim() || "",
    };
    if (prov === "custom" && baseUrl) payload.base_url = baseUrl;
    if (typedKey) payload.api_key = typedKey;
    const res = await rpc("generator_generate", "all", payload);
    if (!genCtx) return;
    if (res.config) {
      genCtx.config = res.config;
      genCtx.keyEditorOpen = false;
      $("#genApiKeyInput").value = "";
      genSyncApiUI();
    }
    genCtx.draftId = res.draft_id || null;
    genCtx.topic = topic;
    genCtx.doc = res.doc;
    genCtx.stats = res.stats;
    genCtx.usage = res.usage;
    genCtx.stage = "preview";
    $("#genPreviewTitleInput").value = res.doc?.meta?.title || "";
    genSyncTargetGrids();
    genSyncControls();
    genRenderPreview();
    genSyncStepUI();
    genRefreshDraftsList();
  } catch (e) {
    if (!genCtx) return;
    genCtx.stage = "config";
    genSyncStepUI();
    genSetError("genError", "genErrorDetails", e);
  } finally {
    stopLoad();
    genClearTimer();
    if (genCtx) {
      genCtx.busy = false;
      genSyncStepUI();
    }
  }
}

async function saveGeneratedDialogue() {
  if (!genCtx || !genCtx.doc || genCtx.busy) return;
  genSetError("genPreviewError", "genPreviewErrorDetails", null);
  if (!guardNotRunning(genCtx.target)) return;
  genCtx.busy = true;
  const saveBtn = $("#genSaveBtn");
  const saveLbl = $("#genSaveBtnLabel");
  if (saveBtn) saveBtn.disabled = true;
  if (saveLbl) saveLbl.textContent = t("gen_saving_btn");
  startLoad();
  let savedRes = null;
  try {
    const title = $("#genPreviewTitleInput")?.value.trim() || "";
    const includeTools = !!$("#genPreviewIncludeTools")?.checked;
    const data = await rpc("generator_save_chat", genCtx.target, {
      target: genCtx.target,
      title,
      include_tools: includeTools,
      doc: genCtx.doc,
    });
    savedRes = data.result || {};
  } catch (e) {
    genSetError("genPreviewError", "genPreviewErrorDetails", e);
  } finally {
    stopLoad();
    if (genCtx) genCtx.busy = false;
    if (saveBtn) saveBtn.disabled = false;
    genSyncControls();
  }
  if (!savedRes) return;
  const targetProv = savedRes.provider || genCtx?.target;
  const targetCid = savedRes.cid;
  if (genCtx) {
    genCtx.doc = null;
    genCtx.draftId = null;
    genCtx.stage = "config";
  }
  closeModal("generateModal", { force: true });
  genClearTimer();
  toast(t("gen_toast_saved", { prov: PROV[targetProv]?.name || targetProv }), "ok");
  try {
    if (targetProv && targetCid) {
      invalidateThreadCache(targetProv, targetCid);
    }
    const pRefresh = refreshAll(false, { silent: true });
    if (targetProv && targetCid) {
      await openThread(targetProv, targetCid, { preserveSys: false });
    }
    pRefresh.catch(() => {});
  } catch (e) {
    toast(e.message || String(e), "err");
  }
}

$("#genProviderSeg")?.addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-api-prov]");
  if (!b || !genCtx || genCtx.busy) return;
  const prov = b.dataset.apiProv;
  if (!prov || prov === genCtx.provider) return;
  genSetError("genError", "genErrorDetails", null);
  genSetDropdownOpen(false);
  genApplyProfileToState(prov, genCtx.config);
  genSyncApiUI();
  genSyncControls();
  rpc("generator_save_config", "all", { provider: prov }).then((cfg) => {
    if (!genCtx) return;
    genCtx.config = cfg;
    if (genCtx.provider === prov) {
      genSyncApiUI();
    }
  }).catch(() => {});
  if (prov === "openrouter" && (genCtx.catalog?.length || 0) <= 8 && !genCtx.fetchedOpenRouter) {
    genRefreshModels("", { silent: true });
  }
});

$("#genFreeOnlyBtn")?.addEventListener("click", () => {
  if (!genCtx) return;
  genCtx.freeOnly = !genCtx.freeOnly;
  if (genCtx.freeOnly) {
    const firstFree = (genCtx.catalog || []).find((m) => m.is_free);
    const curInfo = (genCtx.catalog || []).find((m) => m.id === genCtx.model);
    if (firstFree && (!curInfo || !curInfo.is_free)) {
      genCtx.model = firstFree.id;
      genCtx.modelSearchDirty = false;
      if ($("#genModelInput")) $("#genModelInput").value = firstFree.id;
    }
  }
  genSyncApiUI();
  if (genCtx.dropdownOpen) genRenderModelsDropdown();
  rpc("generator_save_config", "all", { provider: "openrouter", free_only: genCtx.freeOnly, model: genCtx.model }).catch(() => {});
});

$("#genModelInput")?.addEventListener("focus", () => {
  if (!genCtx) return;
  genCtx.modelSearchDirty = false;
  genSetDropdownOpen(true);
});

$("#genModelInput")?.addEventListener("input", (ev) => {
  if (!genCtx) return;
  genCtx.model = ev.target.value.trim();
  genCtx.modelSearchDirty = true;
  genSetDropdownOpen(true);
});

$("#genModelDropBtn")?.addEventListener("click", (ev) => {
  ev.stopPropagation();
  if (!genCtx) return;
  genCtx.modelSearchDirty = false;
  genSetDropdownOpen(!genCtx.dropdownOpen);
  if (genCtx.dropdownOpen) $("#genModelInput")?.focus();
});

$("#genModelDropdown")?.addEventListener("click", (ev) => {
  const opt = ev.target.closest("[data-gen-model-id]");
  if (!opt || !genCtx) return;
  const id = opt.dataset.genModelId;
  genCtx.model = id;
  genCtx.modelSearchDirty = false;
  if ($("#genModelInput")) $("#genModelInput").value = id;
  genSetDropdownOpen(false);
  rpc("generator_save_config", "all", { provider: genCtx.provider, model: id }).catch(() => {});
});

document.addEventListener("pointerdown", (ev) => {
  if (!genCtx?.dropdownOpen) return;
  if (!ev.target.closest("#genModelCombo")) {
    genSetDropdownOpen(false);
  }
});

$("#genEditKeyBtn")?.addEventListener("click", () => {
  if (!genCtx) return;
  genCtx.keyEditorOpen = !genCtx.keyEditorOpen;
  genSyncApiUI();
  if (genCtx.keyEditorOpen) $("#genApiKeyInput")?.focus();
});

$("#genKeyVisBtn")?.addEventListener("click", () => {
  const inp = $("#genApiKeyInput");
  const icoEl = $("#genKeyVisIco");
  if (!inp) return;
  const show = inp.type === "password";
  inp.type = show ? "text" : "password";
  if (icoEl) icoEl.innerHTML = show ? '<use href="#i-eye-off"/>' : '<use href="#i-eye"/>';
});

$("#genBaseUrlInput")?.addEventListener("input", () => {
  if (!genCtx) return;
  genCtx.baseUrl = $("#genBaseUrlInput")?.value.trim() || "";
  genSyncApiUI();
});

$("#genSaveKeyBtn")?.addEventListener("click", async () => {
  if (!genCtx || genCtx.busy) return;
  const prov = genCtx.provider || "openrouter";
  const key = $("#genApiKeyInput")?.value.trim() || "";
  const baseUrl = ($("#genBaseUrlInput")?.value || "").trim();
  const keyOpt = prov === "custom" && genIsLocalUrl(baseUrl || genCtx.baseUrl);
  if (!key && !(prov === "custom" && baseUrl)) {
    genSetError("genError", "genErrorDetails", t("gen_need_key", { provider: genProviderName(prov) }));
    return;
  }
  if (prov === "custom" && !key && keyOpt) {
    try {
      const cfg = await rpc("generator_save_config", "all", { provider: "custom", base_url: baseUrl });
      genCtx.config = cfg;
      genCtx.keyEditorOpen = false;
      genSyncApiUI();
      return;
    } catch (e) {
      genSetError("genError", "genErrorDetails", e);
      return;
    }
  }
  genRefreshModels(key);
});

$("#genRefreshModelsBtn")?.addEventListener("click", () => {
  const key = $("#genApiKeyInput")?.value.trim() || "";
  genRefreshModels(key);
});

$("#genClearKeyBtn")?.addEventListener("click", async () => {
  if (!genCtx || genCtx.busy) return;
  const prov = genCtx.provider || "openrouter";
  try {
    const cfg = await rpc("generator_save_config", "all", { provider: prov, target_provider: prov, clear_key: true });
    genCtx.config = cfg;
    genCtx.keyEditorOpen = true;
    $("#genApiKeyInput").value = "";
    genSyncApiUI();
    toast(t("gen_toast_key_cleared", { provider: genProviderName(prov) }), "ok");
  } catch (e) {
    genSetError("genError", "genErrorDetails", e);
  }
});

$("#genEffortSeg")?.addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-effort]");
  if (!b || !genCtx) return;
  genCtx.effort = b.dataset.effort;
  genSyncControls();
});

$("#genTempRange")?.addEventListener("input", (ev) => {
  if (!genCtx) return;
  const v = Number(ev.target.value);
  if (Number.isFinite(v)) {
    genCtx.temperature = v;
    ev.target.style.setProperty("--range-pct", ((v / 1.4) * 100).toFixed(2) + "%");
    if ($("#genTempVal")) $("#genTempVal").textContent = v.toFixed(1);
  }
});

$("#genFolderModeSeg")?.addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-folder-mode]");
  if (!b || !genCtx) return;
  genCtx.useFolder = b.dataset.folderMode === "folder";
  genSyncControls();
});

$("#genFolderInput")?.addEventListener("input", () => genUpdatePromptState());

$("#genFolderDesktopBtn")?.addEventListener("click", () => {
  const desktop = genCtx?.config?.default_desktop_dir || "";
  if (desktop && $("#genFolderInput")) {
    $("#genFolderInput").value = desktop;
    genUpdatePromptState();
  }
});

$("#genFolderPickBtn")?.addEventListener("click", async () => {
  if (!window.K1ttyDesktop?.pickFolder) return;
  try {
    const res = await window.K1ttyDesktop.pickFolder();
    if (res && !res.cancelled && res.path && $("#genFolderInput")) {
      $("#genFolderInput").value = res.path;
      genUpdatePromptState();
    }
  } catch (e) {
    toast(e.message || String(e), "err");
  }
});

$("#genLengthSeg")?.addEventListener("click", (ev) => {
  const b = ev.target.closest("[data-length]");
  if (!b || !genCtx) return;
  genCtx.length = b.dataset.length;
  genSyncControls();
});

$("#genCustomTurnsInput")?.addEventListener("input", (ev) => {
  if (!genCtx) return;
  genCtx.customTurns = Math.max(1, Math.min(30, Number(ev.target.value) || 6));
  genUpdatePromptState();
});

$("#genLangSelect")?.addEventListener("change", (ev) => {
  if (!genCtx) return;
  genCtx.language = ev.target.value || "auto";
  genUpdatePromptState();
});

$("#genIncludeToolsToggle")?.addEventListener("change", (ev) => {
  if (!genCtx) return;
  genCtx.includeTools = !!ev.target.checked;
  genSyncControls();
});

$("#genPreviewIncludeTools")?.addEventListener("change", (ev) => {
  if (!genCtx) return;
  genCtx.includeTools = !!ev.target.checked;
  genSyncControls();
});

$("#genSystemTemplateInput")?.addEventListener("input", () => genUpdatePromptState());

$("#genResetPromptBtn")?.addEventListener("click", () => {
  if (!genCtx) return;
  if ($("#genSystemTemplateInput")) {
    $("#genSystemTemplateInput").value = genDefaultPrompt();
  }
  genUpdatePromptState();
  rpc("generator_save_config", "all", { reset_generator_prompt: true }).catch(() => {});
  toast(t("gen_toast_prompt_reset"), "ok");
});

function genHandleTargetClick(ev) {
  const b = ev.target.closest("[data-pick-prov]");
  if (!b || !genCtx || genCtx.busy) return;
  genCtx.target = b.dataset.pickProv;
  genSetError("genPreviewError", "genPreviewErrorDetails", null);
  genSyncTargetGrids();
}
$("#genTargetGrid")?.addEventListener("click", genHandleTargetClick);
$("#genPreviewTargetGrid")?.addEventListener("click", genHandleTargetClick);

$("#genPreviewList")?.addEventListener("click", (ev) => {
  if (!genCtx?.doc?.entries) return;
  const editBtn = ev.target.closest("[data-gen-edit]");
  if (editBtn) {
    const idx = Number(editBtn.dataset.genEdit);
    genCtx.editingIdx = genCtx.editingIdx === idx ? -1 : idx;
    genRenderPreview();
    if (genCtx.editingIdx === idx) {
      $(`[data-gen-edit-ta="${idx}"]`, $("#genPreviewList"))?.focus();
    }
    return;
  }
  const cancelBtn = ev.target.closest("[data-gen-edit-cancel]");
  if (cancelBtn) {
    genCtx.editingIdx = -1;
    genRenderPreview();
    return;
  }
  const saveBtn = ev.target.closest("[data-gen-edit-save]");
  if (saveBtn) {
    const idx = Number(saveBtn.dataset.genEditSave);
    const ta = $(`[data-gen-edit-ta="${idx}"]`, $("#genPreviewList"));
    if (ta && genCtx.doc.entries[idx]) {
      genCtx.doc.entries[idx].text = ta.value;
    }
    genCtx.editingIdx = -1;
    genRenderPreview();
    genScheduleDraftSave();
    return;
  }
  const delBtn = ev.target.closest("[data-gen-del]");
  if (delBtn) {
    const idx = Number(delBtn.dataset.genDel);
    if (genCtx.doc.entries.length <= 1) {
      toast(t("gen_cannot_delete_last"), "err");
      return;
    }
    genCtx.doc.entries.splice(idx, 1);
    genCtx.editingIdx = -1;
    genRenderPreview();
    genScheduleDraftSave();
  }
});

$("#genPreviewTitleInput")?.addEventListener("input", () => {
  genScheduleDraftSave();
});

$("#genStepsPill")?.addEventListener("click", (ev) => {
  const stepBtn = ev.target.closest("[data-gen-step]");
  if (!stepBtn || stepBtn.disabled || !genCtx || genCtx.busy || genCtx.stage === "loading") return;
  const step = Number(stepBtn.dataset.genStep);
  if (step === 1) {
    genCtx.stage = "config";
    genCtx.editingIdx = -1;
    genSyncStepUI();
  } else if (step === 2 && genCtx.doc?.entries?.length) {
    genCtx.stage = "preview";
    genRenderPreview();
    genSyncStepUI();
  }
});

$("#genDraftsBtn")?.addEventListener("click", () => {
  if (!genCtx || genCtx.busy) return;
  if (genCtx.stage === "drafts") {
    genCtx.stage = genCtx.prevStage || (genCtx.doc ? "preview" : "config");
  } else {
    genCtx.prevStage = genCtx.stage === "loading" ? "config" : genCtx.stage;
    genCtx.stage = "drafts";
    genRenderDraftsList();
    genRefreshDraftsList();
  }
  genSyncStepUI();
});

$("#genDraftsBackBtn")?.addEventListener("click", () => {
  if (!genCtx || genCtx.busy) return;
  genCtx.stage = genCtx.prevStage || (genCtx.doc ? "preview" : "config");
  genSyncStepUI();
});

$("#genResumeBtn")?.addEventListener("click", () => {
  if (!genCtx?.doc || genCtx.busy) return;
  genCtx.stage = "preview";
  genRenderPreview();
  genSyncStepUI();
});

$("#genDraftsList")?.addEventListener("click", (ev) => {
  const openBtn = ev.target.closest("[data-draft-open]");
  if (openBtn) {
    genOpenDraft(openBtn.dataset.draftOpen);
    return;
  }
  const delBtn = ev.target.closest("[data-draft-del]");
  if (delBtn) {
    genDeleteDraft(delBtn.dataset.draftDel);
  }
});

$("#genRunBtn")?.addEventListener("click", () => runDialogueGenerate());
$("#genRegenBtn")?.addEventListener("click", () => runDialogueGenerate());
$("#genBackBtn")?.addEventListener("click", () => {
  if (!genCtx || genCtx.busy) return;
  genCtx.stage = "config";
  genCtx.editingIdx = -1;
  genSetError("genPreviewError", "genPreviewErrorDetails", null);
  genSyncStepUI();
});
$("#genSaveBtn")?.addEventListener("click", () => saveGeneratedDialogue());

$("#providerTabs").addEventListener("click", (ev) => {
  const b = ev.target.closest(".seg-btn");
  if (!b) return;
  selectProviderTab(b.dataset.prov);
});

let sidebarSearchTimer = 0;
$("#searchInput").addEventListener("input", (ev) => {
  STATE.searchQuery = ev.target.value;
  const has = !!STATE.searchQuery;
  $("#searchClear").classList.toggle("hidden", !has);
  $("#searchKbd")?.classList.toggle("hidden", has);
  if (sidebarSearchTimer) clearTimeout(sidebarSearchTimer);
  sidebarSearchTimer = 0;
  if (fullTextMode) scheduleGlobalSearch();
  else if (STATE.allConvs.length < 400) renderSidebar();
  else sidebarSearchTimer = setTimeout(() => {
    sidebarSearchTimer = 0;
    if (!fullTextMode) renderSidebar();
  }, 45);
});
$("#searchClear").onclick = () => {
  if (sidebarSearchTimer) clearTimeout(sidebarSearchTimer);
  sidebarSearchTimer = 0;
  $("#searchInput").value = "";
  STATE.searchQuery = "";
  fullTextResults = [];
  fullTextLoading = false;
  $("#searchClear").classList.add("hidden");
  $("#searchKbd")?.classList.remove("hidden");
  renderSidebar();
  $("#searchInput").focus();
};

$("#convList").addEventListener("click", (ev) => {
  const treeToggle = ev.target.closest("[data-tree-toggle]");
  if (treeToggle) {
    ev.stopPropagation();
    toggleConvTree(treeToggle.dataset.treeToggle);
    return;
  }
  const more = ev.target.closest("[data-more]");
  const item = ev.target.closest(".conv-item");
  if (!item) return;
  if (more) {
    ev.stopPropagation();
    const rect = more.getBoundingClientRect();
    openCtxMenu(rect.right + 4, rect.bottom + 4, item.dataset.prov, item.dataset.cid, item);
    return;
  }
  const prov = item.dataset.prov;
  const cid = item.dataset.cid;
  if (multiSelectMode || ev.ctrlKey || ev.metaKey || ev.shiftKey) {
    if (!multiSelectMode) setMultiSelect(true);
    toggleSelectConv(prov, cid, ev.shiftKey);
    return;
  }
  const hitKey = item.dataset.hitKey || "";
  const hitKind = item.dataset.hitKind || "";
  const hitQuery = fullTextMode ? STATE.searchQuery.trim() : "";
  openThread(prov, cid, { preserveSys: false }).then(async () => {
    if (!hitKey || STATE.active?.provider !== prov || STATE.active?.id !== cid) return;
    if (hitQuery) {
      const bar = $("#threadSearchBar");
      const input = $("#threadSearchInput");
      if (bar && input) {
        bar.classList.remove("hidden");
        input.value = hitQuery;
      }
    }
    const jumped = await jumpToMessageKey(hitKey, hitKind);
    if (jumped && hitQuery && STATE.active?.provider === prov && STATE.active?.id === cid) {
      openThreadSearch(hitQuery, { autoJump: false });
    }
  });
});

let convScrollAppendRaf = 0;
$("#convList").addEventListener("scroll", () => {
  if (sidebarRendered >= sidebarRows.length || convScrollAppendRaf) return;
  convScrollAppendRaf = requestAnimationFrame(() => {
    convScrollAppendRaf = 0;
    if (sidebarRendered < sidebarRows.length) maybeAppendSidebarRows();
  });
}, { passive: true });

$("#convList").addEventListener("keydown", (ev) => {
  if (ev.key !== "Enter" && ev.key !== " ") return;
  const item = ev.target.closest(".conv-item");
  if (!item || ev.target.closest("[data-more]")) return;
  ev.preventDefault();
  if (multiSelectMode) {
    toggleSelectConv(item.dataset.prov, item.dataset.cid, ev.shiftKey);
    return;
  }
  openThread(item.dataset.prov, item.dataset.cid, { preserveSys: false });
});

$("#provGrid").addEventListener("click", (ev) => {
  if (ev.target.closest("[data-reveal-path]")) return;
  const provRow = ev.target.closest("[data-filter-prov]");
  if (provRow && selectionTouches(provRow)) return;
  const row = ev.target.closest("[data-filter-prov]");
  if (!row) return;
  selectProviderTab(row.dataset.filterProv);
  if (isMobile()) toggleDrawer(true);
});

$("#ovRecent").addEventListener("click", (ev) => {
  const row = ev.target.closest("[data-open-prov]");
  if (!row) return;
  openThread(row.dataset.openProv, row.dataset.openCid, { preserveSys: false });
});

$("#toggleSysBtn").onclick = async () => {
  if (!STATE.active?.hasRendered || transcriptMutationPending()) return;
  STATE.showSys = !STATE.showSys;
  syncSysButton();
  await refreshCurrentTranscript({ filterOnly: true });
  const bar = $("#threadSearchBar");
  if (bar && !bar.classList.contains("hidden") && ($("#threadSearchInput")?.value || "").trim()) {
    scheduleThreadSearch();
  }
};

$("#threadExportBtn").onclick = () => {
  if (STATE.active && !STATE.active.readonlyBackup) {
    openExportModal(STATE.active.provider, STATE.active.id, STATE.active.title);
  }
};
$("#threadConvertBtn").onclick = () => {
  if (STATE.active && !STATE.active.readonlyBackup) {
    openConvertModal(STATE.active.provider, STATE.active.id, STATE.active.title);
  }
};
$("#threadReloadBtn").onclick = () => {
  if (STATE.active && !STATE.active.readonlyBackup) {
    openThread(STATE.active.provider, STATE.active.id, { preserveSys: true });
  }
};
$("#threadBackupsBtn").onclick = () => {
  if (STATE.active && !STATE.active.readonlyBackup) {
    openBackups(STATE.active.provider, STATE.active.id);
  }
};
$("#allBackupsBtn").onclick = () => openBackups("all", null);
$("#refreshAllBtn").onclick = () => refreshAll(true);

document.addEventListener("click", (ev) => {
  const revealEl = ev.target.closest("[data-reveal-path]");
  if (revealEl) {
    ev.preventDefault();
    if (selectionTouches(revealEl)) return;
    ev.stopPropagation();
    revealLocalPath(revealEl.dataset.revealPath);
    return;
  }
  const closeBtn = ev.target.closest("[data-close]");
  if (closeBtn) {
    if (closeBtn.dataset.close === "editModal") {
      requestCloseEditModal(false);
    } else {
      closeModal(closeBtn.dataset.close);
    }
    return;
  }
  if (ev.target.classList.contains("modal-bg")) {
    if (ev.target.id === "editModal") {
      nudgeEditModal();
      return;
    }
    const guardModal = isModalPending(ev.target.id)
      || (ev.target.id === "noticeModal" && !!$("#noticeTextInput")?.value?.trim())
      || (ev.target.id === "tasksModal" && isTasksModalDirty())
      || (ev.target.id === "lockModal" && !!$("#lockReasonInput")?.value?.trim())
      || (ev.target.id === "generateModal" && (genCtx?.stage === "preview" || !!$("#genTopicInput")?.value?.trim() || !!$("#genSysPromptInput")?.value?.trim()));
    if (guardModal) {
      const box = ev.target.querySelector(".modal");
      if (box) {
        box.classList.remove("modal-nudge");
        void box.offsetWidth;
        box.classList.add("modal-nudge");
      }
      return;
    }
    closeModal(ev.target.id);
    return;
  }

  const actEl = ev.target.closest("[data-act]");
  if (!actEl || actEl.disabled) return;
  const act = actEl.dataset.act;
  if (!canMutateTranscript() && ["edit", "cut-tail", "cut-head", "del-single"].includes(act)) return;

  if (act === "edit") {
    openEdit(actEl.dataset.key);
  } else if (act === "cut-tail") {
    openCut(actEl.dataset.key, "tail");
  } else if (act === "cut-head") {
    openCut(actEl.dataset.key, "head");
  } else if (act === "del-single") {
    if (!STATE.active || !guardNotRunning(STATE.active.provider)) return;
    handleArmedClick(actEl, t("confirm"), () => executeDeleteSingle(actEl, actEl.dataset.key));
  } else if (act === "inspect-bk") {
    if (bkModalCtx?.pending) return;
    openBackupResearch(actEl.dataset.prov, actEl.dataset.dir, actEl.dataset.name, actEl.dataset.title, { preserveSys: false });
  } else if (act === "restore-bk") {
    if (bkModalCtx?.pending || !guardNotRunning(actEl.dataset.prov)) return;
    handleArmedClick(actEl, t("confirm"), () => executeRestore(actEl, actEl.dataset.prov, actEl.dataset.dir));
  } else if (act === "delete-bk") {
    if (bkModalCtx?.pending) return;
    handleArmedClick(actEl, t("confirm"), () => executeDeleteBackup(actEl, actEl.dataset.prov, actEl.dataset.dir));
  } else if (act === "clamp") {
    const block = actEl.closest(".msg-block, .notice-block");
    const body = block?.querySelector(".msg-body");
    if (!body) return;
    const hydrated = body.classList.contains("clamped") && body.hasAttribute("data-clamped-preview")
      ? hydrateClampedBody(block)
      : false;
    const clamped = body.classList.toggle("clamped");
    actEl.innerHTML = clamped
      ? `${ico("chev-down")}<span>${esc(t("show_more"))}</span>`
      : `${ico("chev-up")}<span>${esc(t("collapse"))}</span>`;
    if (!clamped && hydrated && typeof applyThreadSearchHighlights === "function") {
      const findBar = $("#threadSearchBar");
      if (findBar && !findBar.classList.contains("hidden")) {
        applyThreadSearchHighlights($("#threadSearchInput")?.value || "", threadFindWholeWord, activeFindEl, block);
      }
    }
    feedScrollbar?.update();
  } else if (act === "expand-full") {
    expandFullBlock(actEl);
  } else if (act === "copy-code") {
    const code = actEl.closest(".code-wrap")?.querySelector("pre")?.textContent ?? "";
    window.K1ttyDesktop.writeText(code).then(() => {
      const orig = actEl.innerHTML;
      actEl.innerHTML = `${ico("check")}<span>${esc(t("copied"))}</span>`;
      setTimeout(() => { actEl.innerHTML = orig; }, 1400);
    });
  }
});

$("#chatFeed")?.addEventListener("toggle", (ev) => {
  const details = ev.target;
  if (!details || details.tagName !== "DETAILS") return;
  if (details.open) {
    const block = details.closest(".tool-block");
    if (block) hydrateToolBlock(block);
  }
  feedScrollbar?.update();
}, true);

document.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") {
    if (marqueeActive || marqueePending) {
      cancelMsgMarquee(true);
      return;
    }
    closeCtxMenu();
    const dd = $("#genModelDropdown");
    if (dd && !dd.classList.contains("hidden")) {
      genSetDropdownOpen(false);
      return;
    }
    const openModals = $$(".modal-bg.open");
    if (openModals.length) {
      let topModal = openModals[openModals.length - 1];
      if (typeof getComputedStyle === "function" && openModals.length > 1) {
        let bestZ = Number(getComputedStyle(topModal).zIndex) || 0;
        for (let i = openModals.length - 2; i >= 0; i--) {
          const z = Number(getComputedStyle(openModals[i]).zIndex) || 0;
          if (z > bestZ) {
            bestZ = z;
            topModal = openModals[i];
          }
        }
      }
      if (topModal.id === "editModal") {
        if (!$("#editFindBar")?.classList.contains("hidden")) {
          toggleEditFindBar(false);
          return;
        }
        requestCloseEditModal(false);
        return;
      }
      if (topModal.id === "tasksModal") {
        if (tasksCtx?.pending) return;
        if (isTasksModalDirty() && tasksCtx && !tasksCtx.escArmed) {
          tasksCtx.escArmed = true;
          const box = topModal.querySelector(".modal");
          if (box) {
            box.classList.remove("modal-nudge");
            void box.offsetWidth;
            box.classList.add("modal-nudge");
          }
          return;
        }
      }
      if (isModalPending(topModal.id)) return;
      closeModal(topModal.id);
      disarmAll();
      return;
    }
    disarmAll();
    if (msgSelectMode && !msgSelectBusy) exitMsgSelectMode();
    return;
  }
  const code = ev.code || (ev.key?.length === 1 ? `Key${ev.key.toUpperCase()}` : ev.key);
  if ((ev.ctrlKey || ev.metaKey) && code === "KeyB") {
    ev.preventDefault();
    toggleDrawer();
    return;
  }
  if ((ev.ctrlKey || ev.metaKey) && code === "KeyF" && $("#editModal").classList.contains("open")) {
    ev.preventDefault();
    toggleEditFindBar(true);
    return;
  }
  if ((ev.ctrlKey || ev.metaKey) && (ev.key === "Enter" || code === "KeyS") && $("#editModal").classList.contains("open")) {
    ev.preventDefault();
    applyEdit();
    return;
  }
  if ((ev.ctrlKey || ev.metaKey) && ev.key === "Enter" && $("#tasksModal")?.classList.contains("open")) {
    ev.preventDefault();
    saveClaudeTasks();
    return;
  }
  if (ev.key === "/" && !["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName) && !document.querySelector?.('.modal-bg.open, dialog[open]')) {
    ev.preventDefault();
    if (!drawerDesktopOpen) toggleDrawer(true);
    if (isMobile()) toggleDrawer(true);
    $("#searchInput").focus();
  }
});

let refreshAllInFlight = null;
let bgRefreshTimer = 0;

function scheduleBackgroundRefresh(delayMs = 900) {
  if (bgRefreshTimer) clearTimeout(bgRefreshTimer);
  bgRefreshTimer = setTimeout(() => {
    bgRefreshTimer = 0;
    const run = () => { refreshAll(false, { silent: true }).catch(() => {}); };
    if (typeof requestIdleCallback === "function") {
      requestIdleCallback(run, { timeout: 1500 });
    } else {
      run();
    }
  }, delayMs);
}

async function refreshAll(force = false, { silent = false } = {}) {
  if (force) invalidateThreadCache();
  if (bgRefreshTimer) {
    clearTimeout(bgRefreshTimer);
    bgRefreshTimer = 0;
  }
  if (!force && refreshAllInFlight) return refreshAllInFlight;
  const refBtn = $("#refreshAllBtn");
  if (!silent) {
    refBtn?.querySelector(".ico")?.classList.add("spin");
    if (!STATE.allConvs.length) $("#convList").innerHTML = convListSkeleton();
    startLoad();
  }
  const task = (async () => {
    try {
      let stateLoaded = false;
      const backupsPromise = rpc("backups_summary", "all", {}).catch(() => null);
      backupsPromise.then((bkRes) => {
        if (!bkRes) return;
        STATE.backupsSummary = bkRes;
        if (stateLoaded && !STATE.active) renderOverview();
      });
      const [stRes, cvRes] = await Promise.all([
        rpc("state", "all", { force }),
        rpc("convs", "all", { refresh: force }),
      ]);
      STATE.providers = stRes.providers || {};
      if (stRes.settings) STATE.settings = stRes.settings;
      STATE.allConvs = cvRes.convs || [];
      stateLoaded = true;
      applyAutoBackupUI();
      applyAutoRestartHubUI();
      renderSidebar();
      if (!STATE.active) renderOverview();
      refreshStatusBadge();
    } catch (e) {
      if (!silent) toast(e.message, "err");
    } finally {
      if (!silent) {
        refBtn?.querySelector(".ico")?.classList.remove("spin");
        stopLoad();
      }
      if (refreshAllInFlight === task) refreshAllInFlight = null;
    }
  })();
  refreshAllInFlight = task;
  return task;
}

function openFromHash() {
  const h = (location.hash || "").replace(/^#/, "");
  if (!h || !h.includes("/")) return false;
  const [prov, ...rest] = h.split("/");
  const cid = decodeURIComponent(rest.join("/"));
  if (PROV[prov] && cid) {
    openThread(prov, cid, { preserveSys: false });
    return true;
  }
  return false;
}

window.addEventListener("hashchange", () => {
  if (!openFromHash()) showOverview();
});

let feedScrollbar = null;
let overviewScrollbar = null;
let convListScrollbar = null;

function attachOverlayScrollbar(scroller, host, { top = 8, bottom = 8, right = 4 } = {}) {
  if (!scroller || !host) return null;
  scroller.classList.add("lg-scroll-host");
  const track = document.createElement("div");
  track.className = "lg-sb-track";
  track.style.setProperty("--sb-top", top + "px");
  track.style.setProperty("--sb-bottom", bottom + "px");
  track.style.setProperty("--sb-right", right + "px");
  const thumb = document.createElement("div");
  thumb.className = "lg-sb-thumb";
  track.appendChild(thumb);
  host.appendChild(track);

  let hideTimer = null;
  let dragging = false;
  let dragStartY = 0;
  let dragStartScroll = 0;
  let dragMaxY = 1;
  let dragMaxScroll = 1;
  let dragPendingY = 0;
  let dragRafId = 0;
  let measureRafId = 0;
  let resizeTimer = 0;
  let scrollRafId = 0;
  let lastScrollTs = 0;
  let lastMeasureTs = 0;
  let lastPingTs = 0;
  let cachedSh = 0;
  let cachedCh = 0;
  let cachedTh = 0;
  let cachedThumbH = 28;
  let cachedMaxScroll = 1;
  let cachedMaxY = 0;
  let hasScroll = false;
  let trackVisible = false;
  let lastThumbHeight = "";
  let lastThumbTransform = "";

  const pingVisible = () => {
    if (!hasScroll) return;
    const now = typeof performance !== "undefined" ? performance.now() : Date.now();
    const wasVisible = trackVisible;
    if (!wasVisible) {
      trackVisible = true;
      track.classList.add("visible");
    }
    if (wasVisible && !dragging && now - lastPingTs < 200) return;
    lastPingTs = now;
    clearTimeout(hideTimer);
    if (!dragging) {
      hideTimer = setTimeout(() => {
        trackVisible = false;
        track.classList.remove("visible");
      }, 1100);
    }
  };

  const syncThumbPos = () => {
    scrollRafId = 0;
    if (!hasScroll) return;
    const ratio = Math.min(1, Math.max(0, scroller.scrollTop / cachedMaxScroll));
    const y = (ratio * cachedMaxY).toFixed(1);
    const transform = `translate3d(0, ${y}px, 0)`;
    if (transform !== lastThumbTransform) {
      thumb.style.transform = transform;
      lastThumbTransform = transform;
    }
  };

  const measure = () => {
    measureRafId = 0;
    lastMeasureTs = typeof performance !== "undefined" ? performance.now() : Date.now();
    const sh = scroller.scrollHeight;
    const ch = scroller.clientHeight;
    const th = track.clientHeight;
    cachedSh = sh;
    cachedCh = ch;
    cachedTh = th;
    if (scroller.classList.contains("hidden") || ch <= 0 || sh <= ch + 2 || th <= 0) {
      hasScroll = false;
      trackVisible = false;
      if (track.classList.contains("has-scroll") || track.classList.contains("visible")) {
        track.classList.remove("has-scroll", "visible");
      }
      return;
    }
    hasScroll = true;
    if (!track.classList.contains("has-scroll")) track.classList.add("has-scroll");
    cachedThumbH = Math.max(28, Math.round((ch / sh) * th));
    cachedMaxScroll = Math.max(1, sh - ch);
    cachedMaxY = Math.max(0, th - cachedThumbH);
    const height = cachedThumbH + "px";
    if (height !== lastThumbHeight) {
      thumb.style.height = height;
      lastThumbHeight = height;
    }
    syncThumbPos();
  };

  const scheduleMeasure = () => {
    if (!measureRafId) measureRafId = requestAnimationFrame(measure);
  };

  const scheduleResizeMeasure = () => {
    if (!scroller.classList.contains("hidden")) {
      const now = typeof performance !== "undefined" ? performance.now() : Date.now();
      if (now - lastScrollTs < 260) return;
    }
    if (resizeTimer) return;
    resizeTimer = setTimeout(() => {
      resizeTimer = 0;
      if (!scroller.classList.contains("hidden")) {
        const tNow = typeof performance !== "undefined" ? performance.now() : Date.now();
        if (tNow - lastScrollTs < 260) return;
      }
      scheduleMeasure();
    }, 80);
  };

  const scheduleScroll = () => {
    if (!hasScroll) {
      scheduleMeasure();
      return;
    }
    if (!scrollRafId) scrollRafId = requestAnimationFrame(syncThumbPos);
  };

  scroller.addEventListener("scroll", () => {
    lastScrollTs = typeof performance !== "undefined" ? performance.now() : Date.now();
    scheduleScroll();
    pingVisible();
  }, { passive: true });

  scroller.addEventListener("pointerenter", () => {
    const now = typeof performance !== "undefined" ? performance.now() : Date.now();
    if (!hasScroll || (now - lastScrollTs >= 260 && now - lastMeasureTs >= 1000)) {
      scheduleMeasure();
    }
    pingVisible();
  }, { passive: true });

  thumb.addEventListener("pointerdown", (ev) => {
    if (ev.button !== 0) return;
    ev.preventDefault();
    ev.stopPropagation();
    if (scroller.id === "feedScroll") cancelBottomSettle();
    measure();
    dragging = true;
    dragStartY = ev.clientY;
    dragStartScroll = scroller.scrollTop;
    dragMaxY = Math.max(1, cachedTh - cachedThumbH);
    dragMaxScroll = Math.max(1, cachedSh - cachedCh);
    track.classList.add("dragging", "visible");
    clearTimeout(hideTimer);
    thumb.setPointerCapture(ev.pointerId);
  });

  thumb.addEventListener("pointermove", (ev) => {
    if (!dragging) return;
    dragPendingY = ev.clientY;
    if (!dragRafId) {
      dragRafId = requestAnimationFrame(() => {
        dragRafId = 0;
        if (!dragging) return;
        const dy = dragPendingY - dragStartY;
        scroller.scrollTop = dragStartScroll + (dy / dragMaxY) * dragMaxScroll;
      });
    }
  });

  const endDrag = () => {
    if (!dragging) return;
    dragging = false;
    if (dragRafId) {
      cancelAnimationFrame(dragRafId);
      dragRafId = 0;
    }
    track.classList.remove("dragging");
    pingVisible();
  };
  thumb.addEventListener("pointerup", endDrag);
  thumb.addEventListener("pointercancel", endDrag);

  track.addEventListener("pointerdown", (ev) => {
    if (ev.target === thumb || ev.button !== 0) return;
    ev.preventDefault();
    if (scroller.id === "feedScroll") cancelBottomSettle();
    measure();
    const rect = track.getBoundingClientRect();
    const clickY = ev.clientY - rect.top - cachedThumbH / 2;
    const maxY = Math.max(1, rect.height - cachedThumbH);
    const ratio = Math.min(1, Math.max(0, clickY / maxY));
    scroller.scrollTop = ratio * cachedMaxScroll;
    pingVisible();
  });

  if (typeof ResizeObserver !== "undefined") {
    const ro = new ResizeObserver(scheduleResizeMeasure);
    ro.observe(scroller);
    if (scroller.firstElementChild && scroller.id !== "feedScroll") ro.observe(scroller.firstElementChild);
  }
  const appearanceLayoutSig = (detail) => {
    const s = detail || window.K1ttyAppearance?.getSettings?.();
    if (!s) return "";
    return `${s.density}|${s.textSize}|${s.lineHeight}|${s.readingWidth}`;
  };
  let lastLayoutSig = appearanceLayoutSig();
  window.addEventListener("resize", scheduleResizeMeasure, { passive: true });
  window.addEventListener("k1tty:appearancechange", (ev) => {
    const nextSig = appearanceLayoutSig(ev?.detail);
    if (nextSig && nextSig === lastLayoutSig) return;
    lastLayoutSig = nextSig;
    scheduleMeasure();
  });
  scheduleMeasure();
  return {
    update: () => {
      scheduleMeasure();
    },
    reset: () => {
      cachedSh = 0;
      scheduleMeasure();
    },
    getMetrics: () => ({ sh: cachedSh, ch: cachedCh, hasScroll }),
    track,
  };
}

function initCustomScrollbars() {
  feedScrollbar = attachOverlayScrollbar($("#feedScroll"), $("#chatWrap"), { top: 8, bottom: 8, right: 4 });
  overviewScrollbar = attachOverlayScrollbar($("#overviewPane"), $(".main-body"), { top: 8, bottom: 8, right: 4 });
  convListScrollbar = attachOverlayScrollbar($("#convList"), $("#convListWrap"), { top: 4, bottom: 8, right: 2 });
}

const PINNED_KEY = "k1tty_pins_v1";
const pinnedSet = new Set();
try {
  const savedPins = JSON.parse(localStorage.getItem(PINNED_KEY) || "[]");
  if (Array.isArray(savedPins)) savedPins.forEach((k) => { if (typeof k === "string") pinnedSet.add(k); });
} catch {}

function savePins() {
  try { localStorage.setItem(PINNED_KEY, JSON.stringify([...pinnedSet])); } catch {}
}

function isPinned(prov, cid) {
  return pinnedSet.has(`${prov}:${cid}`);
}

function togglePin(prov, cid) {
  const key = `${prov}:${cid}`;
  const next = !pinnedSet.has(key);
  if (next) pinnedSet.add(key);
  else pinnedSet.delete(key);
  savePins();
  renderSidebar();
  toast(t(next ? "toast_pinned" : "toast_unpinned"), "ok");
}

let multiSelectMode = false;
const selectedConvKeys = new Set();
let lastSelectedConvKey = "";

function visibleConvKeys() {
  return sidebarRowKeys.slice();
}

function syncBatchBar() {
  const bar = $("#batchBar");
  const btn = $("#multiSelectBtn");
  if (!bar) return;
  bar.classList.toggle("hidden", !multiSelectMode);
  if (btn) {
    btn.setAttribute("aria-pressed", multiSelectMode ? "true" : "false");
    btn.classList.toggle("active-toggle", multiSelectMode);
  }
  if (!multiSelectMode) return;
  const count = selectedConvKeys.size;
  const countEl = $("#batchCount");
  if (countEl) countEl.textContent = t("selected_n", { n: count });
  const vis = visibleConvKeys();
  const allSelected = vis.length > 0 && vis.every((k) => selectedConvKeys.has(k));
  const selAllBtn = $("#batchSelectAllBtn");
  if (selAllBtn) selAllBtn.textContent = t(allSelected ? "deselect_all" : "select_all");
  const expBtn = $("#batchExportBtn");
  const delBtn = $("#batchDeleteBtn");
  if (expBtn) expBtn.disabled = count === 0;
  if (delBtn) {
    delBtn.disabled = count === 0;
    if (count === 0) disarmButton(delBtn);
  }
}

function setMultiSelect(on) {
  const next = !!on;
  if (multiSelectMode === next) {
    syncBatchBar();
    return;
  }
  multiSelectMode = next;
  if (!multiSelectMode) {
    selectedConvKeys.clear();
    lastSelectedConvKey = "";
    disarmButton($("#batchDeleteBtn"));
  }
  renderSidebar();
  syncBatchBar();
}

function applyConvSelection() {
  for (const row of $("#convList").children) {
    if (!row.dataset?.cid) continue;
    const selected = multiSelectMode && selectedConvKeys.has(`${row.dataset.prov}:${row.dataset.cid}`);
    if (row.classList.contains("is-selected") !== selected) row.classList.toggle("is-selected", selected);
  }
  syncBatchBar();
}

function toggleSelectConv(prov, cid, shiftRange = false) {
  const key = `${prov}:${cid}`;
  if (shiftRange && lastSelectedConvKey) {
    const vis = visibleConvKeys();
    const a = vis.indexOf(lastSelectedConvKey);
    const b = vis.indexOf(key);
    if (a >= 0 && b >= 0) {
      const [lo, hi] = a < b ? [a, b] : [b, a];
      for (let i = lo; i <= hi; i++) selectedConvKeys.add(vis[i]);
      lastSelectedConvKey = key;
      applyConvSelection();
      return;
    }
  }
  if (selectedConvKeys.has(key)) selectedConvKeys.delete(key);
  else selectedConvKeys.add(key);
  lastSelectedConvKey = key;
  applyConvSelection();
}

async function runBatchExport() {
  if (!selectedConvKeys.size) return;
  const items = [...selectedConvKeys].map((k) => {
    const idx = k.indexOf(":");
    return { provider: k.slice(0, idx), cid: k.slice(idx + 1) };
  });
  const btn = $("#batchExportBtn");
  if (btn) btn.disabled = true;
  startLoad();
  try {
    const res = await window.K1ttyDesktop.exportBatch(items, "balanced", true);
    if (res?.cancelled) return;
    const saved = Number(res?.saved) || 0;
    const failed = Array.isArray(res?.failed) ? res.failed.length : 0;
    if (saved > 0) toast(t("batch_exported", { n: saved }), "ok");
    if (failed > 0) toast(`${failed} error(s)`, "err");
    setMultiSelect(false);
  } catch (e) {
    toast(e.message || String(e), "err");
  } finally {
    stopLoad();
    syncBatchBar();
  }
}

async function runBatchDelete() {
  if (!selectedConvKeys.size) return;
  const items = [...selectedConvKeys].map((k) => {
    const idx = k.indexOf(":");
    return { provider: k.slice(0, idx), cid: k.slice(idx + 1), key: k };
  });
  const rowByKey = new Map();
  const box = $("#convList");
  if (box) {
    for (const row of box.children) {
      if (row.dataset?.prov && row.dataset?.cid) {
        const k = `${row.dataset.prov}:${row.dataset.cid}`;
        if (selectedConvKeys.has(k)) {
          rowByKey.set(k, row);
          row.classList.add("is-deleting");
        }
      }
    }
  }
  startLoad();
  let deleted = 0;
  let skipped = 0;
  let activeRemoved = false;
  const deletedKeys = new Set();
  try {
    for (const item of items) {
      const rowEl = rowByKey.get(item.key);
      if (isConvLocked(item.provider, item.cid)) {
        rowEl?.classList.remove("is-deleting");
        skipped++;
        continue;
      }
      try {
        const r = await rpc("delete_conv", item.provider, { cid: item.cid, confirm: true });
        await waitJob(r.job_id);
        invalidateThreadCache(item.provider, item.cid);
        deletedKeys.add(item.key);
        selectedConvKeys.delete(item.key);
        pinnedSet.delete(item.key);
        sidebarRowElMap.delete(item.key);
        if (rowEl?.isConnected) {
          rowEl.remove();
          if (box) {
            box.__k1ttyHtml = null;
            box.__k1ttySidebarFp = null;
          }
        }
        if (STATE.active && STATE.active.provider === item.provider && STATE.active.id === item.cid) {
          activeRemoved = true;
        }
        deleted++;
      } catch {
        rowEl?.classList.remove("is-deleting");
        skipped++;
      }
    }
    if (deletedKeys.size) {
      STATE.allConvs = STATE.allConvs.filter((c) => !deletedKeys.has(c.__k1ttyKey || `${c.provider}:${c.id}`));
      updateSidebarProviderCounts();
    }
    savePins();
    if (activeRemoved) showOverview();
    setMultiSelect(false);
    renderSidebar();
    if (!STATE.active) renderOverview();
    if (deleted > 0) toast(t("batch_deleted", { n: deleted }), "ok");
    if (skipped > 0) toast(t("batch_skipped_locked", { n: skipped }), "err");
    rpc("backups_summary", "all", {}).then((bk) => {
      if (bk) {
        STATE.backupsSummary = bk;
        if (!STATE.active) renderOverview();
      }
    }).catch(() => {});
  } finally {
    for (const row of rowByKey.values()) row.classList.remove("is-deleting");
    stopLoad();
  }
}

$("#multiSelectBtn")?.addEventListener("click", () => setMultiSelect(!multiSelectMode));
$("#batchCancelBtn")?.addEventListener("click", () => setMultiSelect(false));
$("#batchSelectAllBtn")?.addEventListener("click", () => {
  const vis = visibleConvKeys();
  const allSelected = vis.length > 0 && vis.every((k) => selectedConvKeys.has(k));
  if (allSelected) vis.forEach((k) => selectedConvKeys.delete(k));
  else vis.forEach((k) => selectedConvKeys.add(k));
  applyConvSelection();
});
$("#batchExportBtn")?.addEventListener("click", runBatchExport);
$("#batchDeleteBtn")?.addEventListener("click", (ev) => {
  ev.stopPropagation();
  if (!selectedConvKeys.size) return;
  handleArmedClick($("#batchDeleteBtn"), t("confirm_delete"), runBatchDelete);
});

let fullTextMode = false;
let fullTextResults = [];
let fullTextLoading = false;
let fullTextTimer = 0;
let fullTextSeq = 0;

function highlightSnippet(text, query) {
  const safe = esc(text || "");
  const q = (query || "").trim();
  if (!q) return safe;
  const escaped = q.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  try {
    return safe.replace(new RegExp(escaped, "gi"), (m) => `<mark>${m}</mark>`);
  } catch {
    return safe;
  }
}

function setFullTextMode(on) {
  fullTextMode = !!on;
  const btn = $("#searchFullTextBtn");
  if (btn) btn.setAttribute("aria-pressed", fullTextMode ? "true" : "false");
  if (fullTextMode) {
    scheduleGlobalSearch();
  } else {
    clearTimeout(fullTextTimer);
    fullTextLoading = false;
    fullTextResults = [];
    renderSidebar();
  }
}

function scheduleGlobalSearch() {
  clearTimeout(fullTextTimer);
  const q = STATE.searchQuery.trim();
  if (!fullTextMode || q.length < 2) {
    fullTextLoading = false;
    fullTextResults = [];
    renderSidebar();
    return;
  }
  fullTextLoading = true;
  renderSidebar();
  const seq = ++fullTextSeq;
  fullTextTimer = setTimeout(async () => {
    try {
      const res = await rpc("search_all", "all", { query: q, limit: 50 });
      if (seq !== fullTextSeq || !fullTextMode) return;
      fullTextResults = Array.isArray(res?.results) ? res.results : [];
    } catch (e) {
      if (seq !== fullTextSeq) return;
      fullTextResults = [];
      toast(e.message || String(e), "err");
    } finally {
      if (seq === fullTextSeq) {
        fullTextLoading = false;
        renderSidebar();
      }
    }
  }, 240);
}

$("#searchFullTextBtn")?.addEventListener("click", () => {
  setFullTextMode(!fullTextMode);
  $("#searchInput")?.focus();
});

let threadFindMatches = [];
let threadFindTotal = 0;
let threadFindIndex = -1;
let threadFindTimer = 0;
let threadFindSeq = 0;
let threadJumpSeq = 0;
let threadFindWholeWord = false;
let activeFindEl = null;
let autoOpenedFindDetails = [];
let activeFindRange = null;
let threadFindHighlightSig = "";
let findBlockRanges = new WeakMap();

function findHighlightApi() {
  return typeof CSS !== "undefined" && !!CSS.highlights && typeof Highlight === "function" && typeof document.createRange === "function";
}

function getBlockElForBody(body) {
  return body?.closest?.(".msg-block, .tool-block, .notice-block") || body?.parentElement || body;
}

function removeBlockFindHighlights(block) {
  if (!block || !findHighlightApi()) return;
  const prev = findBlockRanges.get(block);
  if (!prev || !prev.length) return;
  const all = CSS.highlights.get("k1tty-find");
  const active = CSS.highlights.get("k1tty-find-active");
  for (let i = 0; i < prev.length; i++) {
    const r = prev[i];
    if (all) all.delete(r);
    if (active) active.delete(r);
    if (activeFindRange === r) activeFindRange = null;
  }
  findBlockRanges.delete(block);
  if (all && !all.size) CSS.highlights.delete("k1tty-find");
  if (active && !active.size) CSS.highlights.delete("k1tty-find-active");
}

function isExcludedFindTextNode(node, body) {
  let p = node.parentElement;
  while (p && p !== body) {
    const tag = p.tagName;
    if (tag === "SCRIPT" || tag === "STYLE" || tag === "MARK" || tag === "BUTTON") {
      return true;
    }
    if (p.classList && (p.classList.contains("katex") || p.classList.contains("md-expand-bar") || p.classList.contains("clamp-bar"))) {
      return true;
    }
    p = p.parentElement;
  }
  return false;
}

function collectBodyFindRanges(body, rx, out, limit) {
  const pushFromNode = (textNode) => {
    const val = textNode.nodeValue;
    if (!val || !val.length) return false;
    rx.lastIndex = 0;
    let m = rx.exec(val);
    while (m) {
      if (!m[0].length) {
        rx.lastIndex++;
        m = rx.exec(val);
        continue;
      }
      if (limit > 0 && out.length >= limit) return true;
      const range = document.createRange();
      range.setStart(textNode, m.index);
      range.setEnd(textNode, m.index + m[0].length);
      out.push(range);
      m = rx.exec(val);
    }
    return false;
  };
  if (body.childNodes.length === 1 && body.firstChild.nodeType === 3) {
    pushFromNode(body.firstChild);
    return;
  }
  const walker = document.createTreeWalker(body, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const val = node.nodeValue;
      if (!val || !val.length) return NodeFilter.FILTER_REJECT;
      return isExcludedFindTextNode(node, body) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
    },
  });
  let cur;
  while ((cur = walker.nextNode())) {
    if (pushFromNode(cur)) return;
  }
}

function clearThreadSearchHighlights() {
  activeFindRange = null;
  threadFindHighlightSig = "";
  findBlockRanges = new WeakMap();
  if (findHighlightApi()) {
    CSS.highlights.delete("k1tty-find");
    CSS.highlights.delete("k1tty-find-active");
  }
  const feed = $("#chatFeed");
  if (!feed || typeof feed.querySelectorAll !== "function") return;
  const marks = feed.querySelectorAll("mark.find-hl");
  if (!marks.length) return;
  const parents = new Set();
  for (const mark of marks) {
    const parent = mark.parentNode;
    if (!parent) continue;
    parents.add(parent);
    parent.replaceChild(document.createTextNode(mark.textContent || ""), mark);
  }
  for (const parent of parents) {
    if (typeof parent.normalize === "function") parent.normalize();
  }
}

function buildThreadSearchRegex(query, wholeWord) {
  const tokens = String(query || "").trim().split(/\s+/).filter(Boolean);
  if (!tokens.length) return null;
  const uniq = [...new Set(tokens)].sort((a, b) => b.length - a.length);
  const alt = uniq.map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|");
  if (wholeWord) {
    try {
      return new RegExp(`(?<![\\p{L}\\p{N}_])(?:${alt})(?![\\p{L}\\p{N}_])`, "giu");
    } catch {
      try {
        return new RegExp(`\\b(?:${alt})\\b`, "gi");
      } catch {}
    }
  }
  try {
    return new RegExp(`(?:${alt})`, "gi");
  } catch {
    return null;
  }
}

function applyThreadSearchHighlights(query, wholeWord, activeRow, rootEl = null) {
  const incremental = !!rootEl;
  const useApi = findHighlightApi();
  if (!incremental) {
    clearThreadSearchHighlights();
  } else if (typeof rootEl.querySelectorAll === "function") {
    const oldMarks = rootEl.querySelectorAll("mark.find-hl");
    if (oldMarks.length) {
      const parents = new Set();
      for (const mark of oldMarks) {
        const parent = mark.parentNode;
        if (!parent) continue;
        parents.add(parent);
        parent.replaceChild(document.createTextNode(mark.textContent || ""), mark);
      }
      for (const parent of parents) {
        if (typeof parent.normalize === "function") parent.normalize();
      }
    }
  }
  if (typeof document.createTreeWalker !== "function" || typeof NodeFilter === "undefined") return;
  const rx = buildThreadSearchRegex(query, wholeWord);
  if (!rx) return;
  const scope = rootEl || $("#chatFeed");
  if (!scope || typeof scope.querySelectorAll !== "function") return;
  const bodies = scope.matches?.(".msg-body, .tool-body")
    ? [scope]
    : scope.querySelectorAll(".msg-body, .tool-body");
  const MAX_FIND_RANGES = 2000;
  const MAX_FIND_MARKS = 1500;
  const ranges = [];
  const activeRanges = [];
  const blockRangeMap = new Map();
  const clearedBlocks = incremental && useApi ? new Set() : null;
  let markCount = 0;
  for (let bi = 0; bi < bodies.length; bi++) {
    const body = bodies[bi];
    const blockEl = getBlockElForBody(body);
    if (clearedBlocks && blockEl && !clearedBlocks.has(blockEl)) {
      clearedBlocks.add(blockEl);
      removeBlockFindHighlights(blockEl);
    }
    if (!body.firstChild || body.hasAttribute("data-lazy-tool")) continue;
    const isActiveRow = !!(activeRow && (activeRow === body.parentElement || activeRow.contains(body)));
    if (!isActiveRow && ((useApi && ranges.length >= MAX_FIND_RANGES) || (!useApi && markCount >= MAX_FIND_MARKS))) {
      continue;
    }
    if (isActiveRow && body.hasAttribute("data-clamped-preview")) {
      const blk = body.parentElement;
      const fullTxt = blk?.__k1ttyFullText ?? blk?.__k1ttyItem?.text ?? "";
      rx.lastIndex = 0;
      if (fullTxt && rx.test(fullTxt)) {
        hydrateClampedBody(blk);
      }
    }
    const bodyText = body.textContent || "";
    rx.lastIndex = 0;
    if (!bodyText || !rx.test(bodyText)) continue;
    if (useApi) {
      const targetArr = isActiveRow ? activeRanges : ranges;
      const startIdx = targetArr.length;
      collectBodyFindRanges(body, rx, targetArr, isActiveRow ? 0 : MAX_FIND_RANGES);
      if (blockEl && targetArr.length > startIdx) {
        const prevList = blockRangeMap.get(blockEl);
        if (prevList) {
          for (let ri = startIdx; ri < targetArr.length; ri++) prevList.push(targetArr[ri]);
        } else {
          blockRangeMap.set(blockEl, targetArr.slice(startIdx));
        }
      }
      continue;
    }
    const textNodes = [];
    if (body.childNodes.length === 1 && body.firstChild.nodeType === 3) {
      textNodes.push(body.firstChild);
    } else {
      const walker = document.createTreeWalker(body, NodeFilter.SHOW_TEXT, {
        acceptNode(node) {
          const val = node.nodeValue;
          if (!val || !val.length) return NodeFilter.FILTER_REJECT;
          return isExcludedFindTextNode(node, body) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT;
        },
      });
      let cur;
      while ((cur = walker.nextNode())) textNodes.push(cur);
    }
    for (let ti = 0; ti < textNodes.length; ti++) {
      if (!isActiveRow && markCount >= MAX_FIND_MARKS) break;
      const textNode = textNodes[ti];
      const val = textNode.nodeValue;
      rx.lastIndex = 0;
      let m = rx.exec(val);
      if (!m) continue;
      const frag = document.createDocumentFragment();
      let lastIdx = 0;
      while (m) {
        if (!m[0].length) {
          rx.lastIndex++;
          m = rx.exec(val);
          continue;
        }
        if (!isActiveRow && markCount >= MAX_FIND_MARKS) break;
        if (m.index > lastIdx) {
          frag.appendChild(document.createTextNode(val.slice(lastIdx, m.index)));
        }
        const mark = document.createElement("mark");
        mark.className = isActiveRow ? "find-hl find-hl-active" : "find-hl";
        mark.textContent = m[0];
        frag.appendChild(mark);
        if (!isActiveRow) markCount++;
        lastIdx = m.index + m[0].length;
        m = rx.exec(val);
      }
      if (lastIdx < val.length) {
        frag.appendChild(document.createTextNode(val.slice(lastIdx)));
      }
      textNode.parentNode?.replaceChild(frag, textNode);
    }
  }
  if (useApi) {
    for (const [blk, blkRanges] of blockRangeMap) {
      findBlockRanges.set(blk, blkRanges);
    }
    if (incremental) {
      if (ranges.length) {
        const all = CSS.highlights.get("k1tty-find") || new Highlight();
        for (let i = 0; i < ranges.length; i++) all.add(ranges[i]);
        CSS.highlights.set("k1tty-find", all);
      }
      if (activeRanges.length) {
        const active = CSS.highlights.get("k1tty-find-active") || new Highlight();
        active.priority = 1;
        for (let i = 0; i < activeRanges.length; i++) active.add(activeRanges[i]);
        CSS.highlights.set("k1tty-find-active", active);
        activeFindRange = activeRanges[0];
      }
    } else {
      if (ranges.length) {
        const all = new Highlight();
        for (let i = 0; i < ranges.length; i++) all.add(ranges[i]);
        CSS.highlights.set("k1tty-find", all);
      }
      if (activeRanges.length) {
        const active = new Highlight();
        active.priority = 1;
        for (let i = 0; i < activeRanges.length; i++) active.add(activeRanges[i]);
        CSS.highlights.set("k1tty-find-active", active);
      }
      activeFindRange = activeRanges[0] || null;
      threadFindHighlightSig = `${String(query || "").trim()}\x1f${wholeWord ? 1 : 0}\x1f${transcriptRenderSequence}`;
    }
  }
}

function updateActiveThreadSearchHighlight(query, wholeWord, activeRow) {
  if (!findHighlightApi() || typeof document.createTreeWalker !== "function" || typeof NodeFilter === "undefined") return;
  const rx = buildThreadSearchRegex(query, wholeWord);
  if (!rx || !activeRow || typeof activeRow.querySelectorAll !== "function") {
    CSS.highlights.delete("k1tty-find-active");
    activeFindRange = null;
    return;
  }
  const prevActive = CSS.highlights.get("k1tty-find-active");
  if (prevActive && prevActive.size) {
    const all = CSS.highlights.get("k1tty-find") || new Highlight();
    for (const r of prevActive) all.add(r);
    CSS.highlights.set("k1tty-find", all);
  }
  const blockEl = getBlockElForBody(activeRow);
  removeBlockFindHighlights(blockEl);
  const bodies = activeRow.matches?.(".msg-body, .tool-body")
    ? [activeRow]
    : activeRow.querySelectorAll(".msg-body, .tool-body");
  const activeRanges = [];
  for (let bi = 0; bi < bodies.length; bi++) {
    const body = bodies[bi];
    if (!body.firstChild || body.hasAttribute("data-lazy-tool")) continue;
    const bodyText = body.textContent || "";
    rx.lastIndex = 0;
    if (!bodyText || !rx.test(bodyText)) continue;
    collectBodyFindRanges(body, rx, activeRanges, 0);
  }
  if (activeRanges.length) {
    const active = new Highlight();
    active.priority = 1;
    for (let i = 0; i < activeRanges.length; i++) active.add(activeRanges[i]);
    CSS.highlights.set("k1tty-find-active", active);
    if (blockEl) findBlockRanges.set(blockEl, activeRanges);
  } else {
    CSS.highlights.delete("k1tty-find-active");
  }
  activeFindRange = activeRanges[0] || null;
}

function clearThreadFindMarks() {
  if (activeFindEl) {
    activeFindEl.classList.remove("find-active");
    activeFindEl = null;
  }
  if (autoOpenedFindDetails.length) {
    for (const d of autoOpenedFindDetails) {
      if (d?.isConnected) d.open = false;
    }
    autoOpenedFindDetails = [];
  }
  clearThreadSearchHighlights();
}

function closeThreadSearch() {
  clearTimeout(threadFindTimer);
  threadFindSeq++;
  threadJumpSeq++;
  threadFindMatches = [];
  threadFindTotal = 0;
  threadFindIndex = -1;
  clearThreadFindMarks();
  const bar = $("#threadSearchBar");
  if (bar) bar.classList.add("hidden");
  const count = $("#threadSearchCount");
  if (count) count.textContent = "";
}

function openThreadSearch(prefill = "", { autoJump = true } = {}) {
  if (!STATE.active || STATE.active.readonlyBackup) return;
  const bar = $("#threadSearchBar");
  const input = $("#threadSearchInput");
  if (!bar || !input) return;
  bar.classList.remove("hidden");
  if (prefill) input.value = prefill;
  input.focus({ preventScroll: true });
  input.select();
  if (input.value.trim()) scheduleThreadSearch({ autoJump });
}

function scrollBlockIntoView(el) {
  if (!el) return;
  el.scrollIntoView({ behavior: "auto", block: "center" });
}

async function jumpToMessageKey(key, kind = "") {
  if (!key || !STATE.active) return false;
  const jumpSeq = ++threadJumpSeq;
  const context = STATE.active;
  const stale = () => jumpSeq !== threadJumpSeq || STATE.active !== context;
  const findEl = () => feedRowMap.get(String(key)) || $(`#chatFeed [data-key="${CSS.escape(key)}"]`);

  const focusFound = (el) => {
    if (!el || stale()) return;
    cancelBottomSettle();
    const q = ($("#threadSearchInput")?.value || "").trim();
    const sig = q ? `${q}\x1f${threadFindWholeWord ? 1 : 0}\x1f${transcriptRenderSequence}` : "";
    const reuseHighlights = !!q && findHighlightApi() && threadFindHighlightSig === sig && (CSS.highlights.has("k1tty-find") || CSS.highlights.has("k1tty-find-active"));
    if (reuseHighlights) {
      if (activeFindEl) {
        activeFindEl.classList.remove("find-active");
        activeFindEl = null;
      }
      if (autoOpenedFindDetails.length) {
        for (const d of autoOpenedFindDetails) {
          if (d?.isConnected) d.open = false;
        }
        autoOpenedFindDetails = [];
      }
    } else {
      clearThreadFindMarks();
    }
    activeFindEl = el;
    el.classList.add("find-active");
    hydrateToolBlock(el, { highlight: false });
    hydrateClampedBody(el, { expand: true });
    const opened = [];
    el.querySelectorAll("details").forEach((d) => {
      if (!d.open) {
        d.open = true;
        opened.push(d);
      }
    });
    autoOpenedFindDetails = opened;
    if (q) {
      if (reuseHighlights) updateActiveThreadSearchHighlight(q, threadFindWholeWord, el);
      else applyThreadSearchHighlights(q, threadFindWholeWord, el);
    }
    scrollBlockIntoView(el);
    const scroll = $("#feedScroll");
    if (scroll && el.offsetHeight > scroll.clientHeight * 0.7) {
      if (activeFindRange) {
        const rect = activeFindRange.getBoundingClientRect();
        if (rect.height > 0) {
          const box = scroll.getBoundingClientRect();
          scroll.scrollTop += rect.top - box.top - (scroll.clientHeight - rect.height) / 2;
        }
      } else {
        const activeMark = el.querySelector("mark.find-hl-active");
        if (activeMark) scrollBlockIntoView(activeMark);
      }
    }
    updateScrollBtn();
    feedScrollbar?.update();
  };

  let el = findEl();
  if (el) {
    focusFound(el);
    return true;
  }

  const targetShowSys = STATE.showSys || (!!kind && kind !== "user" && kind !== "assistant");
  if (targetShowSys && !STATE.showSys) {
    STATE.showSys = true;
    syncSysButton();
  }

  const token = ++STATE.loadingThreadToken;
  beginThreadTransition(token, { update: !!context.hasRendered });
  try {
    const page = await rpc("entries", context.provider, {
      cid: context.id,
      around_key: String(key),
      limit: 45,
      include_tools: targetShowSys,
    });
    if (stale() || token !== STATE.loadingThreadToken) return false;
    context.transcriptCache?.clear();
    const committed = await applyTranscriptResponse(page, {
      preserve: false,
      showSys: targetShowSys,
      scrollMode: "none",
      windowKey: String(key),
      skipFindHighlights: true,
    });
    if (!committed || stale()) return false;
    el = findEl();
    if (el) {
      focusFound(el);
    } else {
      const findBar = $("#threadSearchBar");
      if (findBar && !findBar.classList.contains("hidden")) {
        applyThreadSearchHighlights($("#threadSearchInput")?.value || "", threadFindWholeWord, activeFindEl);
      }
    }
    return true;
  } catch (e) {
    if (!stale() && token === STATE.loadingThreadToken) {
      toast(e?.message || String(e), "err");
    }
    return false;
  } finally {
    finishThreadTransition(token);
  }
}

function syncThreadFindCount() {
  const el = $("#threadSearchCount");
  if (!el) return;
  const q = ($("#threadSearchInput")?.value || "").trim();
  if (!q) {
    el.textContent = "";
    return;
  }
  if (!threadFindMatches.length) {
    el.textContent = t("find_no_matches");
    return;
  }
  const base = `${threadFindIndex + 1} / ${threadFindMatches.length}`;
  el.textContent = threadFindTotal > threadFindMatches.length ? `${base} (${threadFindTotal})` : base;
}

function stepThreadMatch(delta) {
  if (!threadFindMatches.length) return;
  threadFindIndex = (threadFindIndex + delta + threadFindMatches.length) % threadFindMatches.length;
  syncThreadFindCount();
  const match = threadFindMatches[threadFindIndex];
  jumpToMessageKey(match.key, match.kind);
}

function scheduleThreadSearch({ autoJump = true } = {}) {
  clearTimeout(threadFindTimer);
  const q = ($("#threadSearchInput")?.value || "").trim();
  if (!q || !STATE.active || STATE.active.readonlyBackup) {
    threadJumpSeq++;
    threadFindSeq++;
    threadFindMatches = [];
    threadFindTotal = 0;
    threadFindIndex = -1;
    clearThreadFindMarks();
    syncThreadFindCount();
    return;
  }
  if (autoJump) threadJumpSeq++;
  const seq = ++threadFindSeq;
  const { provider, id } = STATE.active;
  const wholeWord = threadFindWholeWord;
  threadFindTimer = setTimeout(async () => {
    try {
      if (seq !== threadFindSeq || !STATE.active || STATE.active.provider !== provider || STATE.active.id !== id) return;
      const includeTools = !!STATE.showSys;
      const res = await rpc("search_thread", provider, { cid: id, query: q, include_tools: includeTools, whole_word: wholeWord });
      if (seq !== threadFindSeq || !STATE.active || STATE.active.provider !== provider || STATE.active.id !== id) return;
      threadFindMatches = Array.isArray(res?.matches) ? res.matches : [];
      threadFindTotal = Number(res?.total) || threadFindMatches.length;
      if (autoJump) {
        threadFindIndex = threadFindMatches.length ? threadFindMatches.length - 1 : -1;
        syncThreadFindCount();
        if (threadFindIndex >= 0) {
          const match = threadFindMatches[threadFindIndex];
          jumpToMessageKey(match.key, match.kind);
        } else {
          clearThreadFindMarks();
        }
      } else {
        const activeKey = activeFindEl?.dataset?.key;
        const idx = activeKey ? threadFindMatches.findIndex((m) => String(m.key) === activeKey) : -1;
        threadFindIndex = idx >= 0 ? idx : (threadFindMatches.length ? threadFindMatches.length - 1 : -1);
        syncThreadFindCount();
        if (threadFindIndex >= 0) {
          applyThreadSearchHighlights(q, threadFindWholeWord, activeFindEl);
        } else {
          clearThreadFindMarks();
        }
      }
    } catch {
      if (seq === threadFindSeq) {
        threadFindMatches = [];
        threadFindTotal = 0;
        threadFindIndex = -1;
        clearThreadFindMarks();
        syncThreadFindCount();
      }
    }
  }, 260);
}

$("#threadFindBtn")?.addEventListener("click", () => {
  const bar = $("#threadSearchBar");
  if (bar && !bar.classList.contains("hidden")) closeThreadSearch();
  else openThreadSearch();
});
$("#threadSearchClose")?.addEventListener("click", closeThreadSearch);
$("#threadSearchInput")?.addEventListener("input", () => scheduleThreadSearch());
$("#threadSearchWordBtn")?.addEventListener("click", () => {
  threadFindWholeWord = !threadFindWholeWord;
  const btn = $("#threadSearchWordBtn");
  if (btn) {
    btn.setAttribute("aria-pressed", String(threadFindWholeWord));
    btn.classList.toggle("active-toggle", threadFindWholeWord);
  }
  scheduleThreadSearch();
  $("#threadSearchInput")?.focus({ preventScroll: true });
});
$("#threadSearchInput")?.addEventListener("keydown", (ev) => {
  if (ev.key === "Escape") {
    ev.preventDefault();
    ev.stopPropagation();
    closeThreadSearch();
  } else if (ev.key === "Enter") {
    ev.preventDefault();
    stepThreadMatch(ev.shiftKey ? -1 : 1);
  }
});
$("#threadSearchPrev")?.addEventListener("click", () => stepThreadMatch(-1));
$("#threadSearchNext")?.addEventListener("click", () => stepThreadMatch(1));

let lastContextStats = null;
let slimCtx = null;

function fmtTokens(n) {
  const v = Number(n) || 0;
  if (v >= 1000000) return (v / 1000000).toFixed(2) + "M";
  if (v >= 1000) return (v / 1000).toFixed(v >= 100000 ? 0 : 1) + "K";
  return String(v);
}

function syncOptionalHeaderTools() {
  const prefs = window.K1ttyAppearance?.getSettings?.() || { showTokenCounter: true, showSlimTool: true };
  const live = !!(STATE.active && !STATE.active.readonlyBackup);
  const tokPill = $("#threadTokenPill");
  const slimBtn = $("#threadSlimBtn");
  const showTok = live && prefs.showTokenCounter !== false && !!lastContextStats;
  const showSlim = live && prefs.showSlimTool !== false;
  if (tokPill) tokPill.classList.toggle("hidden", !showTok);
  if (slimBtn) slimBtn.classList.toggle("hidden", !showSlim);
  syncTopThreadSep();
}

let contextStatsTimer = 0;

function scheduleContextStats(provider, cid, token) {
  if (contextStatsTimer) {
    clearTimeout(contextStatsTimer);
    contextStatsTimer = 0;
  }
  contextStatsTimer = setTimeout(() => {
    contextStatsTimer = 0;
    if (token !== STATE.loadingThreadToken || !STATE.active || STATE.active.provider !== provider || STATE.active.id !== cid) return;
    const run = () => {
      if (token !== STATE.loadingThreadToken || !STATE.active || STATE.active.provider !== provider || STATE.active.id !== cid) return;
      loadContextStats(provider, cid, token);
    };
    if (typeof requestIdleCallback === "function") {
      requestIdleCallback(run, { timeout: 600 });
    } else {
      run();
    }
  }, 140);
}

async function loadContextStats(provider, cid, token) {
  lastContextStats = null;
  const tokPill = $("#threadTokenPill");
  if (tokPill) {
    tokPill.classList.add("hidden");
    tokPill.classList.remove("is-warn", "is-heavy");
  }
  try {
    const st = await rpc("context_stats", provider, { cid });
    if (!st || st.cancelled || token !== STATE.loadingThreadToken || !STATE.active || STATE.active.id !== cid) return;
    lastContextStats = st;
    if (tokPill) {
      const total = Number(st.total_tokens) || 0;
      const txt = $("#threadTokenText");
      if (txt) txt.textContent = `~${fmtTokens(total)} ${t("tok_unit")}`;
      tokPill.classList.toggle("is-heavy", total >= 140000);
      tokPill.classList.toggle("is-warn", total >= 80000 && total < 140000);
      tokPill.title = `${t("slim_total_tok")}: ~${fmtTokens(total)} ${t("tok_unit")} · ${t("slim_think_tok")}: ~${fmtTokens(st.thinking_tokens)} · ${t("slim_tool_tok")}: ~${fmtTokens(st.tool_tokens)}`;
    }
    syncOptionalHeaderTools();
  } catch {
    if (token === STATE.loadingThreadToken) syncOptionalHeaderTools();
  }
}

function syncSlimControlsDisabled(disabled) {
  const rm = $("#slimRemoveThinking");
  const tr = $("#slimTrimTools");
  if (rm) rm.disabled = !!disabled;
  if (tr) tr.disabled = !!disabled;
  $$("[data-slim-kb]", $("#slimThresholdChips")).forEach((b) => {
    b.disabled = !!disabled;
  });
}

async function refreshSlimPreview() {
  const ctx = slimCtx;
  if (!ctx || ctx.pending) return;
  const reqId = ++ctx.request;
  const applyBtn = $("#slimApplyBtn");
  disarmButton(applyBtn);
  const removeThinking = $("#slimRemoveThinking").checked;
  const trimTools = $("#slimTrimTools").checked;
  try {
    const prev = await rpc("preview_slim", ctx.provider, {
      cid: ctx.cid,
      remove_thinking: removeThinking,
      trim_heavy_tools: trimTools,
      tool_threshold_kb: ctx.thresholdKb,
    });
    if (slimCtx !== ctx || ctx.request !== reqId || ctx.pending || !$("#slimModal")?.classList.contains("open")) return;
    ctx.preview = prev;
    $("#slimThinkingMeta").textContent = `${prev.thinking_count} · ${fmtSize(prev.thinking_bytes)} (~${fmtTokens(prev.thinking_tokens)} ${t("tok_unit")})`;
    $("#slimToolsMeta").textContent = `${prev.heavy_tool_count} · ${fmtSize(prev.heavy_tool_bytes)} (~${fmtTokens(prev.heavy_tool_tokens)} ${t("tok_unit")})`;
    const sav = $("#slimSavings");
    if (!prev.can_slim) {
      $("#slimOptionsCard").classList.add("hidden");
      sav.textContent = t("slim_unsupported");
      applyBtn.disabled = true;
      return;
    }
    $("#slimOptionsCard").classList.remove("hidden");
    if (prev.total_affected > 0) {
      sav.textContent = t("slim_savings_txt", {
        n: prev.total_affected,
        size: fmtSize(prev.freed_bytes),
        tok: fmtTokens(prev.freed_tokens),
      });
      applyBtn.disabled = false;
    } else {
      sav.textContent = t("slim_nothing");
      applyBtn.disabled = true;
    }
  } catch (e) {
    if (slimCtx !== ctx || ctx.request !== reqId || !$("#slimModal")?.classList.contains("open")) return;
    ctx.preview = null;
    $("#slimSavings").textContent = e.message || String(e);
    applyBtn.disabled = true;
  }
}

async function openSlimModal() {
  if (!STATE.active || STATE.active.readonlyBackup) return;
  const { provider, id } = STATE.active;
  const ctx = slimCtx = { provider, cid: id, thresholdKb: 4, preview: null, pending: false, request: 0 };
  const reqId = ++ctx.request;
  syncSlimControlsDisabled(false);
  $("#slimRemoveThinking").checked = true;
  $("#slimTrimTools").checked = true;
  $$("[data-slim-kb]", $("#slimThresholdChips")).forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.slimKb) === 4);
  });
  $("#slimStatsGrid").innerHTML = `<div class="slim-stat"><b>...</b><span>${esc(t("calc"))}</span></div>`;
  $("#slimSavings").textContent = t("calc");
  $("#slimHeaviestWrap").classList.add("hidden");
  const applyBtn = $("#slimApplyBtn");
  disarmButton(applyBtn);
  applyBtn.disabled = true;
  openModal("slimModal");
  try {
    const st = lastContextStats?.cid === id ? lastContextStats : await rpc("context_stats", provider, { cid: id });
    if (slimCtx !== ctx || ctx.request !== reqId || !$("#slimModal")?.classList.contains("open")) return;
    lastContextStats = st;
    $("#slimStatsGrid").innerHTML = `
      <div class="slim-stat"><b>~${fmtTokens(st.total_tokens)}</b><span>${esc(t("slim_total_tok"))}</span></div>
      <div class="slim-stat"><b>~${fmtTokens(st.thinking_tokens)}</b><span>${esc(t("slim_think_tok"))} (${st.thinking_steps})</span></div>
      <div class="slim-stat"><b>~${fmtTokens(st.tool_tokens)}</b><span>${esc(t("slim_tool_tok"))} (${st.tool_steps})</span></div>`;
    const heaviest = Array.isArray(st.heaviest) ? st.heaviest : [];
    if (heaviest.length) {
      $("#slimHeaviestWrap").classList.remove("hidden");
      $("#slimHeaviestList").innerHTML = heaviest.map((h) => `
        <button type="button" class="slim-heavy-item" data-jump-key="${esc(h.key || "")}" data-jump-kind="${esc(h.kind || "")}">
          <span class="slim-heavy-tok">~${fmtTokens(h.tokens)} ${esc(t("tok_unit"))}</span>
          <span class="slim-heavy-prev">${esc(h.label ? `${h.label}: ${h.preview}` : h.preview)}</span>
        </button>`).join("");
    }
    await refreshSlimPreview();
  } catch (e) {
    if (slimCtx === ctx && $("#slimModal")?.classList.contains("open")) {
      toast(e.message || String(e), "err");
    }
  }
}

async function executeSlim() {
  const ctx = slimCtx;
  if (!ctx || ctx.pending) return;
  if (!guardNotRunning(ctx.provider)) return;
  if (!beginTranscriptMutation(ctx)) return;
  ctx.pending = true;
  ctx.request++;
  syncSlimControlsDisabled(true);
  const applyBtn = $("#slimApplyBtn");
  applyBtn.disabled = true;
  startLoad();
  let changed = false;
  try {
    const r = await rpc("apply_slim", ctx.provider, {
      cid: ctx.cid,
      remove_thinking: $("#slimRemoveThinking").checked,
      trim_heavy_tools: $("#slimTrimTools").checked,
      tool_threshold_kb: ctx.thresholdKb,
      confirm: true,
    });
    const job = await waitJob(r.job_id);
    const res = job.result || {};
    changed = res.changed !== false;
    invalidateThreadCache(ctx.provider, ctx.cid);
    ctx.pending = false;
    if (slimCtx === ctx) closeModal("slimModal", { force: true });
    await finishTranscriptMutation(ctx, changed);
    toast(t("slim_done", { size: fmtSize(res.freed_bytes || 0), tok: fmtTokens(res.freed_tokens || 0) }), "ok");
    if (STATE.active && STATE.active.provider === ctx.provider && STATE.active.id === ctx.cid) {
      loadContextStats(ctx.provider, ctx.cid, STATE.loadingThreadToken);
    }
    scheduleBackgroundRefresh();
  } catch (e) {
    ctx.pending = false;
    await finishTranscriptMutation(ctx, changed);
    toast(e.message || String(e), "err");
  } finally {
    ctx.pending = false;
    stopLoad();
    if (slimCtx === ctx) {
      syncSlimControlsDisabled(false);
      disarmButton(applyBtn);
      applyBtn.disabled = !(ctx.preview?.can_slim && ctx.preview?.total_affected > 0);
    }
  }
}

$("#threadTokenPill")?.addEventListener("click", openSlimModal);
$("#threadSlimBtn")?.addEventListener("click", openSlimModal);
$("#slimRemoveThinking")?.addEventListener("change", refreshSlimPreview);
$("#slimTrimTools")?.addEventListener("change", refreshSlimPreview);
$("#slimThresholdChips")?.addEventListener("click", (ev) => {
  const chip = ev.target.closest("[data-slim-kb]");
  if (!chip || !slimCtx || slimCtx.pending) return;
  slimCtx.thresholdKb = Number(chip.dataset.slimKb) || 4;
  $$("[data-slim-kb]", $("#slimThresholdChips")).forEach((b) => b.classList.toggle("active", b === chip));
  refreshSlimPreview();
});
$("#slimHeaviestList")?.addEventListener("click", (ev) => {
  const row = ev.target.closest("[data-jump-key]");
  if (!row || !row.dataset.jumpKey || slimCtx?.pending) return;
  closeModal("slimModal");
  jumpToMessageKey(row.dataset.jumpKey, row.dataset.jumpKind || "");
});
$("#slimApplyBtn")?.addEventListener("click", (ev) => {
  ev.stopPropagation();
  if (!slimCtx || slimCtx.pending || $("#slimApplyBtn").disabled) return;
  handleArmedClick($("#slimApplyBtn"), t("confirm"), executeSlim);
});

let cmdItems = [];
let cmdIndex = 0;

function closeCmdPalette() {
  closeModal("cmdPaletteModal");
}

function buildCmdEntries(rawQuery) {
  const q = (rawQuery || "").trim().toLowerCase();
  const out = [];
  const actions = [
    { group: "actions", icon: "sliders", title: t("palette_open_settings"), meta: "", run: () => window.K1ttyAppearance?.open() },
    { group: "actions", icon: "sparkles", title: t("palette_open_generate"), meta: "", run: () => openGenerateModal() },
    { group: "actions", icon: "upload", title: t("import_k1tty"), meta: "", run: () => openImportModal() },
    { group: "actions", icon: "history", title: t("backups"), meta: "", run: () => openBackups("all", null) },
    { group: "actions", icon: "file-text", title: t("palette_toggle_fulltext"), meta: "Ctrl+Shift+F", run: () => { toggleDrawer(true); setFullTextMode(true); $("#searchInput")?.focus(); } },
    { group: "actions", icon: "check-square", title: t("palette_toggle_select"), meta: "", run: () => { toggleDrawer(true); setMultiSelect(!multiSelectMode); } },
    { group: "actions", icon: "eye", title: t("palette_toggle_privacy"), meta: "", run: () => setPrivacy(!PRIVACY_ON) },
  ];
  if (STATE.active && !STATE.active.readonlyBackup) {
    actions.unshift({ group: "actions", icon: "sparkles", title: t("palette_open_slim"), meta: "", run: () => openSlimModal() });
    actions.unshift({ group: "actions", icon: "search", title: t("find_in_chat_tip"), meta: "Ctrl+F", run: () => openThreadSearch() });
  }
  const matchedActions = actions.filter((a) => !q || a.title.toLowerCase().includes(q));
  if (matchedActions.length) out.push({ header: t("palette_actions"), items: matchedActions });

  ensureConvIndex();
  const chatLimit = q ? 10 : 6;
  const matchedChats = [];
  for (let i = 0; i < STATE.allConvs.length && matchedChats.length < chatLimit; i++) {
    const c = STATE.allConvs[i];
    if (q) {
      const hay = c.__k1ttySearch !== undefined
        ? c.__k1ttySearch
        : `${c.title || ""}\x1f${c.subtitle || ""}`.toLowerCase();
      if (!hay.includes(q)) continue;
    }
    matchedChats.push({
      group: "chats",
      prov: c.provider,
      title: c.title || c.id,
      meta: fmtShortMtime(c.mtime),
      run: () => openThread(c.provider, c.id, { preserveSys: false }),
    });
  }
  if (matchedChats.length) out.push({ header: t("palette_chats"), items: matchedChats });

  const allThemes = window.K1ttyAppearance?.allThemes || [];
  const matchedThemes = allThemes
    .map((th) => ({ id: th, label: window.K1ttyAppearance.getThemeLabel(th, CUR_LANG) }))
    .filter((th) => !q || th.label.toLowerCase().includes(q) || th.id.includes(q))
    .slice(0, q ? 12 : 6)
    .map((th) => ({
      group: "themes",
      icon: "sparkles",
      title: th.label,
      meta: th.id,
      run: () => window.K1ttyAppearance?.update({ theme: th.id }),
    }));
  if (matchedThemes.length) out.push({ header: t("palette_themes"), items: matchedThemes });
  return out;
}

function renderCmdPalette() {
  const input = $("#cmdPaletteInput");
  const list = $("#cmdPaletteList");
  if (!list) return;
  const groups = buildCmdEntries(input?.value || "");
  cmdItems = [];
  if (!groups.length) {
    list.innerHTML = `<div class="cmd-empty">${esc(t("palette_empty"))}</div>`;
    cmdIndex = -1;
    return;
  }
  let html = "";
  for (const g of groups) {
    html += `<div class="cmd-group-lbl">${esc(g.header)}</div>`;
    for (const item of g.items) {
      const idx = cmdItems.length;
      cmdItems.push(item);
      const icoHtml = item.prov ? aiImg(item.prov) : ico(item.icon || "command");
      html += `<button type="button" class="cmd-item${idx === 0 ? " active" : ""}" data-cmd-idx="${idx}" role="option" aria-selected="${idx === 0 ? "true" : "false"}">
        <span class="cmd-item-ico">${icoHtml}</span>
        <span class="cmd-item-title">${esc(item.title)}</span>
        ${item.meta ? `<span class="cmd-item-meta">${esc(item.meta)}</span>` : ""}
      </button>`;
    }
  }
  cmdIndex = 0;
  list.innerHTML = html;
}

function setCmdActive(next) {
  if (!cmdItems.length) return;
  cmdIndex = (next + cmdItems.length) % cmdItems.length;
  $$("[data-cmd-idx]", $("#cmdPaletteList")).forEach((el) => {
    const on = Number(el.dataset.cmdIdx) === cmdIndex;
    el.classList.toggle("active", on);
    el.setAttribute("aria-selected", on ? "true" : "false");
    if (on) el.scrollIntoView({ block: "nearest" });
  });
}

function executeCmdItem(idx) {
  const item = cmdItems[idx];
  if (!item) return;
  closeCmdPalette();
  item.run();
}

function openCmdPalette() {
  const modal = $("#cmdPaletteModal");
  const input = $("#cmdPaletteInput");
  if (!modal || !input) return;
  input.value = "";
  renderCmdPalette();
  openModal("cmdPaletteModal");
  requestAnimationFrame(() => input.focus({ preventScroll: true }));
}

$("#cmdPaletteBtn")?.addEventListener("click", openCmdPalette);
$("#cmdPaletteInput")?.addEventListener("input", renderCmdPalette);
$("#cmdPaletteInput")?.addEventListener("keydown", (ev) => {
  if (ev.key === "ArrowDown") { ev.preventDefault(); setCmdActive(cmdIndex + 1); }
  else if (ev.key === "ArrowUp") { ev.preventDefault(); setCmdActive(cmdIndex - 1); }
  else if (ev.key === "Enter") { ev.preventDefault(); executeCmdItem(cmdIndex); }
  else if (ev.key === "Escape") { ev.preventDefault(); closeCmdPalette(); }
});
$("#cmdPaletteList")?.addEventListener("click", (ev) => {
  const btn = ev.target.closest("[data-cmd-idx]");
  if (!btn) return;
  executeCmdItem(Number(btn.dataset.cmdIdx));
});

window.addEventListener("k1tty:find", () => {
  if (STATE.active && !STATE.active.readonlyBackup) {
    openThreadSearch();
  } else {
    toggleDrawer(true);
    const s = $("#searchInput");
    s?.focus();
    s?.select();
  }
});

window.addEventListener("k1tty:globalfind", () => {
  toggleDrawer(true);
  setFullTextMode(true);
  const s = $("#searchInput");
  s?.focus();
  s?.select();
});

window.addEventListener("k1tty:palette", () => {
  const modal = $("#cmdPaletteModal");
  if (modal?.classList.contains("open")) closeCmdPalette();
  else openCmdPalette();
});

window.addEventListener("k1tty:save", () => {
  if ($("#editModal")?.classList?.contains("open")) applyEdit();
});

window.addEventListener("k1tty:appearancechange", () => {
  syncOptionalHeaderTools();
  const prefs = window.K1ttyAppearance?.getSettings?.();
  if (prefs?.showTokenCounter !== false && !lastContextStats && STATE.active && !STATE.active.readonlyBackup) {
    loadContextStats(STATE.active.provider, STATE.active.id, STATE.loadingThreadToken);
  }
});

document.addEventListener("keydown", (ev) => {
  if (!window.K1ttyDesktop && (ev.ctrlKey || ev.metaKey) && !ev.altKey && ev.code === "KeyK" && !document.querySelector?.('.modal-bg.open:not(#cmdPaletteModal), dialog[open]')) {
    ev.preventDefault();
    const modal = $("#cmdPaletteModal");
    if (modal?.classList.contains("open")) closeCmdPalette();
    else openCmdPalette();
  }
});

initCustomScrollbars();
applyI18n({ skipSidebar: true });

async function boot() {
  const listEl = $("#convList");
  if (listEl && !listEl.querySelector(".skel-item")) listEl.innerHTML = convListSkeleton();
  const pRefresh = refreshAll(false);
  if (!openFromHash()) renderOverview();
  await pRefresh;
}

wsConnect();
