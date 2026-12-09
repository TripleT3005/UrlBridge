# Changelog

All notable changes to UrlBridge, grouped by version in the style of [Keep a Changelog](https://keepachangelog.com/). The section of each version is used as its release notes. Changes on `dev` that are not released yet are collected under [Unreleased] and move into the section of the next version.

Alle wichtigen Änderungen an UrlBridge, gegliedert nach Version im Stil von [Keep a Changelog](https://keepachangelog.com/de/). Der Abschnitt einer Version wird als ihre Release-Notizen verwendet. Änderungen auf `dev`, die noch nicht veröffentlicht sind, stehen unter [Unreleased] und wandern mit der nächsten Version in deren Abschnitt.

## [Unreleased]

### English

#### Changed
- The application manifest of `UrlBridge.exe` carries the program version instead of a fixed 1.0.0.0.

#### Fixed
- Uninstalling from *Settings → Apps* now asks for administrator rights (UAC) instead of ending without removing anything.
- A link no longer contacts every network share in the configuration: only the program of the link's protocol is looked up, and `--validate` still checks all of them. Before, a file server that could not be reached delayed every link, even to local programs, and even `--help`.

### Deutsch

#### Geändert
- Das Anwendungsmanifest von `UrlBridge.exe` trägt die Programmversion statt fest 1.0.0.0.

#### Behoben
- Die Deinstallation über *Einstellungen → Apps* fragt jetzt nach Administratorrechten (UAC), statt zu enden, ohne etwas zu entfernen.
- Ein Link kontaktiert nicht mehr jede Netzwerkfreigabe der Konfiguration: Gesucht wird nur das Programm des Protokolls im Link, `--validate` prüft weiterhin alle. Bisher verzögerte ein nicht erreichbarer Dateiserver jeden Link, auch auf lokale Programme, und sogar `--help`.

## [1.1.0] - 2026-12-07

### English

#### Added
- The release ZIP comes with a build provenance attestation, verifiable with `gh attestation verify`.

#### Changed
- The folder in the release ZIP is named `UrlBridge-<version>-windows-x64` like the ZIP itself.
- `--validate` also warns about Python, Node.js, Java, Perl, Ruby, MSBuild, `explorer.exe` and other programs that can turn a value from a link into code.
- The exe no longer needs the Visual C++ Redistributable, because the C runtime is now built in.
- Updated third-party components: windows-sys 0.101.0.

#### Fixed
- Program paths with umlauts or other non-ASCII characters are no longer rejected as too long before they reach the Windows limit of 259 characters.
- If `Install.ps1` rejects a new configuration or cannot copy the files, it now also restores the language files and `Uninstall.ps1` of the previous installation, not only the exe and the configuration.
- With Windows set to Chinese (for example `zh-CN`, `zh-TW` or `zh-HK`), UrlBridge now uses the bundled Simplified or Traditional Chinese translation instead of English. `"language": "zh-CN"` in the configuration works the same way.

#### Security
- The permission check follows junctions and symbolic links in the path and also checks the folders of the real location, which could otherwise be swapped unnoticed. A local path whose link leads to a network share is rejected; use the UNC path instead.
- Programs on a share of this computer itself, such as `\\localhost\C$\…`, `\\127.0.0.1\…` or the own computer name, are rejected instead of skipping the permission check that applies to local programs.
- A link can no longer change the text of its own event log entry: `%` is logged as `％`, so the Event Viewer does not treat sequences such as `%20` as placeholders.
- Several internal hardenings: the configuration and the language files are limited in size while they are read instead of being checked beforehand, so they cannot grow between check and read, and a helper that reads text returned by Windows is marked as unsafe so that the compiler requires each use to be justified.

### Deutsch

#### Neu
- Die Release-ZIP hat einen Herkunftsnachweis, prüfbar mit `gh attestation verify`.

#### Geändert
- Der Ordner in der Release-ZIP heißt wie die ZIP selbst `UrlBridge-<Version>-windows-x64`.
- `--validate` warnt auch bei Python, Node.js, Java, Perl, Ruby, MSBuild, `explorer.exe` und weiteren Programmen, bei denen aus einem Wert im Link Code werden kann.
- Die exe braucht das Visual C++ Redistributable nicht mehr, weil die C-Laufzeit jetzt eingebaut ist.
- Fremdkomponenten aktualisiert: windows-sys 0.101.0.

#### Behoben
- Programmpfade mit Umlauten oder anderen Nicht-ASCII-Zeichen gelten nicht mehr als zu lang, bevor sie die Windows-Grenze von 259 Zeichen erreichen.
- Lehnt `Install.ps1` eine neue Konfiguration ab oder kann die Dateien nicht kopieren, stellt es jetzt auch die Sprachdateien und `Uninstall.ps1` der bisherigen Installation wieder her, nicht nur die exe und die Konfiguration.
- Ist Windows auf Chinesisch eingestellt (etwa `zh-CN`, `zh-TW` oder `zh-HK`), verwendet UrlBridge jetzt die mitgelieferte Übersetzung in vereinfachtem bzw. traditionellem Chinesisch statt Englisch. `"language": "zh-CN"` in der Konfiguration funktioniert ebenso.

#### Sicherheit
- Die Rechteprüfung folgt Junctions und symbolischen Links im Pfad und prüft auch die Ordner am tatsächlichen Ort, die sich sonst unbemerkt austauschen ließen. Ein lokaler Pfad, dessen Link auf eine Netzwerkfreigabe führt, wird abgelehnt; stattdessen den UNC-Pfad verwenden.
- Programme auf einer Freigabe des eigenen Rechners, etwa `\\localhost\C$\…`, `\\127.0.0.1\…` oder der eigene Rechnername, werden abgelehnt, statt die Rechteprüfung für lokale Programme zu umgehen.
- Ein Link kann den Text seines eigenen Eintrags im Ereignisprotokoll nicht mehr verändern: `%` wird als `％` protokolliert, damit die Ereignisanzeige Folgen wie `%20` nicht als Platzhalter behandelt.
- Mehrere interne Härtungen: Konfiguration und Sprachdateien werden beim Lesen in der Größe begrenzt statt vorher geprüft, sodass sie zwischen Prüfung und Lesen nicht wachsen können, und eine Hilfsfunktion, die von Windows gelieferten Text liest, ist als unsicher markiert, sodass der Compiler für jede Verwendung eine Begründung verlangt.

## [1.0.0] - 2026-11-24

### English

#### Added
- 36 more languages, so UrlBridge now speaks 38 languages, including Arabic and Hebrew with right-to-left dialogs. [LANGUAGES.md](LANGUAGES.md) lists them all; the new translations are AI-generated and not yet checked by native speakers.

#### Changed
- First stable version: the configuration format, the command line and the exit codes are now considered stable.

### Deutsch

#### Neu
- 36 weitere Sprachen, UrlBridge gibt es damit in 38 Sprachen, darunter Arabisch und Hebräisch mit Dialogen von rechts nach links. [LANGUAGES.md](LANGUAGES.md) listet alle auf; die neuen Übersetzungen sind von einer KI erzeugt und noch nicht von Muttersprachlern geprüft.

#### Geändert
- Erste stabile Version: Konfigurationsformat, Kommandozeile und Exit-Codes gelten jetzt als stabil.

## [0.2.1] - 2026-11-16

### English

#### Security
- Reading the permissions of a file now checks the data returned by Windows directly at every access. This addresses three findings of the code analysis; no way to exploit them is known, and the behavior is unchanged.

### Deutsch

#### Sicherheit
- Beim Lesen der Rechte einer Datei werden die von Windows gelieferten Daten jetzt direkt bei jedem Zugriff geprüft. Das behebt drei Meldungen der Codeanalyse; ein Weg, sie auszunutzen, ist nicht bekannt, und das Verhalten ist unverändert.

## [0.2.0] - 2026-11-15

### English

#### Added
- German as a second language: dialogs, messages and console output follow the Windows display language and fall back to English.
- Language files in the `lang` folder next to the program, so further languages can be added as plain text files; [LANGUAGES.md](LANGUAGES.md) lists them.
- The optional setting `language` in the configuration uses one language for all users.

#### Changed
- `Install.ps1` also installs the `lang` folder.
- `--validate` shows the language in use and warns about language files that standard users can modify; such files are ignored.

### Deutsch

#### Neu
- Deutsch als zweite Sprache: Dialoge, Meldungen und Konsolenausgabe folgen der Anzeigesprache von Windows und fallen auf Englisch zurück.
- Sprachdateien im Ordner `lang` neben dem Programm, damit sich weitere Sprachen als einfache Textdateien ergänzen lassen; [LANGUAGES.md](LANGUAGES.md) listet sie auf.
- Die optionale Einstellung `language` in der Konfiguration legt eine Sprache für alle Benutzer fest.

#### Geändert
- `Install.ps1` installiert auch den Ordner `lang`.
- `--validate` zeigt die verwendete Sprache und warnt vor Sprachdateien, die Standardbenutzer verändern können; solche Dateien werden ignoriert.

## [0.1.0] - 2026-11-15

### English

#### Added
- Custom URL protocols that start a configured program, for example `bridge-rdp://pc0042` for Remote Desktop.
- One configuration file for all protocols, changeable only by administrators.
- Strict value types for everything that comes from a link: `host`, `hostname`, `ipv4`, `integer`, `token` and `choice`.
- A confirmation dialog before every start that shows the program and its arguments.
- Checks that the configuration, UrlBridge and local target programs cannot be modified by standard users.
- Entries in the Windows event log for every start, cancellation and rejected link.
- `--test` to see what a link would start and `--validate` to check the configuration.
- `Install.ps1` and `Uninstall.ps1` for installation by hand or by software distribution, with an entry under *Settings → Apps*.

### Deutsch

#### Neu
- Eigene URL-Protokolle, die ein festgelegtes Programm starten, zum Beispiel `bridge-rdp://pc0042` für Remotedesktop.
- Eine Konfigurationsdatei für alle Protokolle, die nur Administratoren ändern können.
- Strenge Wertetypen für alles, was aus einem Link kommt: `host`, `hostname`, `ipv4`, `integer`, `token` und `choice`.
- Ein Bestätigungsdialog vor jedem Start, der das Programm und seine Argumente zeigt.
- Prüfungen, dass Standardbenutzer weder die Konfiguration noch UrlBridge noch lokale Zielprogramme verändern können.
- Einträge im Windows-Ereignisprotokoll für jeden Start, jeden Abbruch und jeden abgelehnten Link.
- `--test` zeigt, was ein Link starten würde, und `--validate` prüft die Konfiguration.
- `Install.ps1` und `Uninstall.ps1` für die Installation von Hand oder per Softwareverteilung, mit Eintrag unter *Einstellungen → Apps*.
