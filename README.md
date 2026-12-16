# DayCommander

Dwupanelowy menedżer plików w trybie tekstowym dla **Windows**, w stylu Norton / Midnight Commandera.
Napisany od zera w **C# (.NET 10)** z biblioteką **[Terminal.Gui](https://github.com/gui-cs/Terminal.Gui) 2.6**.
Nie zawiera kodu Midnight Commandera.

Działa też na Linuksie i macOS, ale głównym celem jest Windows (Windows Terminal / konsola Windows 10+).

## Uruchomienie

```bash
dotnet run --project src/DayCommander -- [lewy_katalog] [prawy_katalog]
```

Samodzielny plik `.exe` dla Windows (nie wymaga zainstalowanego .NET):

```bash
dotnet publish src/DayCommander -c Release -r win-x64 --self-contained -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=true -o publish
```

Gotowy `DayCommander.exe` buduje też CI (GitHub Actions, artefakt `DayCommander-win-x64`).

## Klawisze

| Klawisz | Działanie |
|---|---|
| `Tab` | przełączenie panelu |
| `Enter` | wejście do katalogu / otwarcie pliku skojarzonym programem / wykonanie wiersza poleceń |
| `Backspace` | katalog nadrzędny (gdy wiersz poleceń jest pusty) |
| `Insert` | zaznacz / odznacz plik |
| `+`, `\`, `*` | zaznacz wg maski, odznacz wg maski, odwróć zaznaczenie |
| `F3` | podgląd (tekst / hex, `F4` przełącza) |
| `F4` | edycja w zewnętrznym edytorze (`%DAYCOMMANDER_EDITOR%`, `%EDITOR%` lub Notatnik) |
| `F5` / `F6` | kopiuj / przenieś lub zmień nazwę |
| `F7` / `F8` | utwórz katalog / usuń |
| `F9` | sortowanie, ukryte pliki |
| `F10` | wyjście |
| `Alt+F1` / `Alt+F2` | wybór dysku dla lewego / prawego panelu |
| `Ctrl+R` / `Ctrl+U` | odśwież / zamień panele |
| `Ctrl+Enter` | wstaw nazwę pliku do wiersza poleceń |

Wpisywany tekst trafia do wiersza poleceń pod panelami. Polecenie jest wykonywane przez `cmd.exe`
(na Linuksie `/bin/sh`), a jego wynik pokazuje się w podglądzie. `cd <katalog>` zmienia katalog panelu.

## Struktura

```
src/DayCommander.Core/   logika bez UI: stan panelu, sortowanie, zaznaczanie, operacje na plikach
src/DayCommander/        interfejs Terminal.Gui: panele, pasek klawiszy, wiersz poleceń, podgląd, okna dialogowe
tests/                   testy jednostkowe (xUnit) dla DayCommander.Core
```

```bash
dotnet test
```

## Ograniczenia obecnej wersji

- Operacje na plikach wykonują się synchronicznie (brak paska postępu i anulowania przy dużych kopiach).
- Wiersz poleceń tylko przechwytuje wynik – programy interaktywne (np. `python` bez argumentów) nie działają.
- Brak: wbudowanego edytora, menu `F2`/`F9` w stylu mc, wyszukiwania, porównywania katalogów, archiwów, FTP/SFTP, konfiguracji.
