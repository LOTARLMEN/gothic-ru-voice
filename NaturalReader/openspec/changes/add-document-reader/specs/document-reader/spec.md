## ADDED Requirements

### Requirement: Read the open document on demand
The plugin SHALL read only the current standard document in page order when the player presses R.

#### Scenario: Book or note opened
- **WHEN** игрок открывает записку или книгу на пюпитре
- **THEN** до нажатия R речь отсутствует
- **AND** нажатие R запускает чтение русского текста с первой страницы

#### Scenario: No readable document
- **WHEN** документ пуст, закрыт или плагин отключён
- **THEN** плагин не перехватывает R и не запускает речь

### Requirement: Stop and restart
The plugin SHALL stop speech on a second R press, document closure with background reading disabled, replacement, game load or exit.

#### Scenario: Reused document number
- **WHEN** после закрытия книги игрок открывает записку с тем же номером и нажимает R
- **THEN** звучит только записка

#### Scenario: Restart
- **WHEN** игрок нажимает R после остановки или завершения
- **THEN** текущий документ читается с начала

### Requirement: Configure local narration
The Union menu SHALL persist enabled state, narrator and rate independently of dialogue settings.

#### Scenario: Change voice
- **WHEN** игрок меняет голос и скорость в меню Union
- **THEN** следующий запуск чтения использует выбранные параметры

#### Scenario: Missing voice
- **WHEN** выбранный голос недоступен
- **THEN** плагин пробует доступный локальный русский голос или оставляет документ открытым без озвучки

### Requirement: Preview narrator settings
Плагин SHALL воспроизводить пробную фразу при изменении голоса, скорости или громкости в меню Union.

#### Scenario: Adjust volume
- **WHEN** игрок меняет параметры несколько раз подряд при включённом чтении
- **THEN** каждое изменение сразу запускает пробную фразу с новыми параметрами и отменяет предыдущую
- **AND** при нулевой громкости или выходе из меню пробная речь прекращается

### Requirement: Optional background reading
Плагин SHALL продолжать чтение после закрытия документа при включённом фоновом чтении. По умолчанию режим выключен.

#### Scenario: Stop while walking
- **WHEN** игрок закрывает книгу во время фонового чтения и нажимает R в игре
- **THEN** речь прекращается, режим остаётся включённым
- **AND** после остановки или естественного завершения речи R снова обрабатывается игрой

### Requirement: Stream Silero narration
Плагин SHALL поддерживать Айдара и Евгения в меню Union и запускать локальный синтез автоматически.

#### Scenario: Listen to a long book
- **WHEN** игрок выбирает голос Silero и нажимает R
- **THEN** первая фраза звучит до завершения синтеза книги
- **AND** словарь ударений применяется только к произносимому тексту
- **AND** R отменяет воспроизведение и очередь, включая фоновый режим

#### Scenario: Missing local runtime
- **WHEN** среда Silero отсутствует
- **THEN** плагин пробует локальную озвучку Windows
