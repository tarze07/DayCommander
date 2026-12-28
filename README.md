# DayCommander

Dwupanelowy menedżer plików w trybie tekstowym dla **Windows**, w stylu Norton / Midnight Commandera.
Napisany od zera w **C# (.NET 10)** z biblioteką **[Terminal.Gui](https://github.com/gui-cs/Terminal.Gui) 2.6**.
Nie zawiera kodu Midnight Commandera.

Działa też na Linuksie i macOS, ale głównym celem jest Windows (Windows Terminal / konsola Windows 10+).

## Pobranie

W zakładce **Releases** na GitHubie są dwie paczki ZIP:

- `DayCommander-vX.Y.Z-win-x64.zip`: wersja w C#, `DayCommander.exe` plus README. Exe działa bez instalacji i bez .NET.
- `DayCommander-rs-vX.Y.Z-win-x64.zip`: ta sama aplikacja napisana w Rust (patrz [Wersja w Rust](#wersja-w-rust--ratatui)), `DayCommander-rs.exe` ma ok. 2,5 MB,
  plus skrypty `dc.cmd` i `dc.ps1` (konsola zostaje po wyjściu w katalogu z panelu, patrz niżej).

Rozpakuj ZIP (prawy przycisk → **Wyodrębnij wszystkie...**) i uruchom exe z rozpakowanego katalogu.
Sumy kontrolne są w `SHA256SUMS.txt`.

## Uruchomienie

```bash
dotnet run --project src/DayCommander -- [lewy_katalog] [prawy_katalog]
```

Samodzielny plik `.exe` dla Windows (nie wymaga zainstalowanego .NET):

```bash
dotnet publish src/DayCommander -c Release -r win-x64 --self-contained -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=true -o publish
```

CI (GitHub Actions) buduje też obie paczki ZIP tak samo jak wydanie: artefakty `DayCommander-win-x64` i `DayCommander-rs-win-x64`.

### Nowe wydanie

1. Opisz zmiany w `release-notes/vX.Y.Z.md` i zmerguj je do `main`. Bez tego pliku GitHub sam wygeneruje listę zmian.
2. Uruchom wydanie na jeden z dwóch sposobów:
   - **Przyciskiem na GitHubie:** Actions → **release** → **Run workflow**. Wybierz gałąź `main`, wpisz wersję (np. `0.5.0`) i kliknij **Run workflow**. Tag `v0.5.0` powstanie sam.
   - **Gitem:** wypchnij tag na `main`:

```bash
git tag v0.5.0 origin/main
```

```bash
git push origin v0.5.0
```

Workflow `release` buduje na Windowsie obie wersje (C# i Rust) z podaną wersją i uruchamia wszystkie testy.
Skrypt `scripts/package.ps1` pakuje każde exe do osobnego ZIP-a, rozpakowuje go poleceniem Windows `Expand-Archive`
i sprawdza `--version` rozpakowanego exe. Potem workflow publikuje wydanie z dwoma plikami `.zip` i `SHA256SUMS.txt`.
Gotowe wydania są w zakładce **Releases**.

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
| `F5` / `F6` | kopiuj / przenieś lub zmień nazwę (z oknem postępu, `Esc` anuluje) |
| `F7` / `F8` | utwórz katalog / usuń |
| `F9` | menu rozwijane (otwiera się po stronie aktywnego panelu) |
| `F10` | wyjście (konsola przechodzi do katalogu z aktywnego panelu) |
| `Alt+F1` / `Alt+F2` | wybór dysku dla lewego / prawego panelu |
| `Alt+F7` | wyszukiwanie plików |
| `Ctrl+R` / `Ctrl+U` | odśwież / zamień panele |
| `Ctrl+Enter` | wstaw nazwę pliku do wiersza poleceń |
| `Ctrl+O` | schowaj panele – konsola z wynikami poleceń (jak w mc); `Ctrl+O` lub `exit` przywraca panele |
| `Alt+P` / `Alt+N` | poprzednie / następne polecenie z historii |
| `Alt+H` | lista historii poleceń (wybrane trafia do wiersza poleceń) |

Wpisywany tekst trafia do wiersza poleceń pod panelami. Polecenie jest wykonywane przez `cmd.exe`
(na Linuksie `/bin/sh`) w zwykłej konsoli, jak w mc: panele chowają się na czas polecenia i wracają
od razu po jego zakończeniu, a jego wynik widać po **Ctrl+O**. Działają też programy interaktywne.
`cd <katalog>` (także `cd ..`, `cd \`, `cd /d D:\x`, samo `D:`) zmienia katalog panelu.

W konsoli **Ctrl+O** można wpisywać kolejne polecenia, a `cd` zmienia katalog; **↑** / **↓** przegląda historię,
`Esc` czyści wiersz. Po powrocie (**Ctrl+O** lub `exit`) aktywny panel przechodzi do katalogu ustawionego w konsoli.
Historia poleceń (do 200) jest zapisywana w pliku `history.txt` obok `settings.json`.

## Menu (F9)

| Menu | Pozycje |
|---|---|
| **Left** / **Right** | kolejność sortowania (ponowny wybór odwraca kolejność), filtr plików wg maski, pokaż/ukryj ukryte pliki, wybór dysku, odświeżenie |
| **File** | podgląd, edycja, kopiowanie, przenoszenie, nowy katalog, usuwanie, zaznaczanie wg maski, odwracanie zaznaczenia, wyjście |
| **Command** | wyszukiwanie plików, zamiana paneli, porównanie katalogów, rozmiary katalogów, pomoc |

*Porównanie katalogów* zaznacza w obu panelach pliki, których brakuje po drugiej stronie albo które się różnią:
tryb szybki (nowsza data), według rozmiaru lub dokładny (porównanie zawartości bajt po bajcie).
*Rozmiary katalogów* liczy łączny rozmiar zaznaczonych katalogów (albo wszystkich) i pokazuje go w kolumnie *Size*.

## Wyszukiwanie plików (Alt+F7)

Formularz: katalog startowy (domyślnie katalog aktywnego panelu), maska nazwy (kilka masek rozdzielonych
`;` lub `,`, np. `*.cs;*.txt`), opcjonalnie tekst do znalezienia w plikach oraz opcje: podkatalogi,
pomijanie ukrytych, wielkość liter, wyrażenie regularne (.NET).

Wyniki pojawiają się na bieżąco: ścieżka względem katalogu startowego, a przy szukaniu tekstu także numer
i treść pierwszego pasującego wiersza. `Enter` (*Chdir*) przechodzi do pliku: panel wchodzi do jego katalogu
i ustawia na nim kursor. `F3` (*View*) otwiera podgląd od znalezionego wiersza. *Stop* zatrzymuje szukanie,
zostawiając wyniki, *Again* wraca do formularza z poprzednimi ustawieniami, `Esc` zamyka.

Pliki są czytane blokami, więc szukanie tekstu w dużych plikach binarnych nie zużywa dużo pamięci i daje się
przerwać w każdej chwili. Łącza (junction, symlink) do katalogów nie są odwiedzane, bo mogą tworzyć pętle.
Poza Windowsem pomijane są `/proc`, `/sys` i `/dev`, chyba że szukanie zaczyna się w nich.

## Ustawienia (menu Options)

| Pozycja | Co robi |
|---|---|
| **Configuration...** | automatyczny zapis przy wyjściu, zapamiętywanie katalogów paneli |
| **Confirmation...** | czy pytać przed usunięciem, nadpisaniem pliku i wyjściem |
| **Editor...** | program dla `F4` (pełna ścieżka do programu; puste = `%EDITOR%` albo Notatnik) |
| **Skin...** | kolory całego programu (patrz [Skórki](#skórki)) |
| **Save setup** | zapisuje od razu ustawienia i stan obu paneli |

Zmiany opcji zapisują się od razu. Stan paneli (katalog, sortowanie, ukryte pliki) zapisuje się przy wyjściu,
jeśli włączony jest automatyczny zapis, albo przez *Save setup*. Przy starcie panele wracają do zapamiętanych
katalogów, chyba że katalogi podano w wierszu poleceń albo już nie istnieją.

Plik ustawień: `%APPDATA%\DayCommander\settings.json` (Linux/macOS: `~/.config/DayCommander/settings.json`).
To zwykły JSON, można go edytować ręcznie. Jeśli jest uszkodzony, program startuje z ustawieniami domyślnymi,
pokazuje ostrzeżenie i zostawia kopię jako `settings.json.bak`.

## Skórki

**Options → Skin...** otwiera listę skórek. Przesuwanie się po liście od razu zmienia kolory całego ekranu:
paneli, menu, okien dialogowych i podglądu. **OK** zostawia wybraną skórkę i zapisuje ją w ustawieniach,
a **Cancel** albo `Esc` przywraca poprzednią.

Wbudowane skórki:

| Skórka | Wygląd |
|---|---|
| **Classic (blue)** | klasyczny niebieski wygląd mc (domyślna) |
| **Retro (cyan on blue)** | turkusowy tekst na niebieskim, jak w starych commanderach z DOS-a |
| **Dark** | szary tekst na czarnym tle |
| **Light** | czarny tekst na białym tle, kursor niebieski |
| **High contrast** | biel i żółć na czerni, dla słabiej widzących i jasnych pomieszczeń |
| **Green phosphor** | zielony monitor |
| **Amber phosphor** | bursztynowy monitor |
| **Nord (24-bit colour)** | chłodne, stonowane kolory; wymaga terminala z pełnym kolorem (np. Windows Terminal) |

### Własne skórki

Własną skórkę zapisz jako plik JSON w katalogu `skins` obok pliku ustawień, na przykład
`%APPDATA%\DayCommander\skins\moja.json`. Pojawi się na liście pod nazwą z pola `name`.

```json
{
  "name": "Moja skórka",
  "base": "dark",
  "colors": {
    "panel": "bright green on black",
    "cursor": "black on #FFD700",
    "directory": "white on black"
  }
}
```

- `base` to skórka wbudowana, z której pochodzą kolory niewymienione w pliku: `classic`, `retro`, `dark`,
  `light`, `contrast`, `green`, `amber` albo `nord`. Domyślnie jest to `classic`.
- Kolory zapisuje się jako `"tekst on tło"`. Kolor to nazwa (`black`, `blue`, `green`, `cyan`, `red`,
  `magenta`, `yellow`, `gray`, `dark gray`, `bright blue`, `bright green`, `bright cyan`, `bright red`,
  `bright magenta`, `bright yellow`, `white`) albo `#RRGGBB`.
- Elementy, które można ustawić:
  - panele: `panel`, `panelFrame`, `panelHeader`, `directory`, `executable`, `hidden`, `selected`,
    `cursor`, `cursorSelected`, `activePath`, `error`;
  - dolne wiersze: `keyNumber`, `keyLabel`, `commandLine`;
  - podgląd: `viewer`, `viewerStatus`;
  - okna i menu: `dialog`, `dialogFocus`, `dialogHotKey`, `dialogInput`, `menu`, `menuFocus`,
    `menuHotKey`, `errorDialog`, `errorDialogFocus`.
- Plik z błędem jest pomijany, a okno *Skin...* pokazuje, co jest w nim nie tak. Plik o nazwie skórki
  wbudowanej (np. `dark.json`) zastępuje ją.

## Kopiowanie, przenoszenie i usuwanie

Operacje działają w tle, a okno postępu pokazuje bieżący plik, pasek dla pliku i dla całości,
liczbę plików, prędkość oraz szacowany czas do końca. `Esc` lub przycisk *Cancel* przerywa operację
po bieżącym fragmencie 1 MB. Niedokończony plik jest usuwany, a przy przenoszeniu źródło zostaje nietknięte.
Pliki skopiowane przed przerwaniem zostają w katalogu docelowym.

### Gdy plik docelowy już istnieje

Operacja zatrzymuje się i pyta osobno o każdy plik, pokazując rozmiar i datę obu wersji
oraz informację, która jest nowsza:

| Odpowiedź | Działanie |
|---|---|
| **Yes** | nadpisz ten plik |
| **No** (domyślna, `Enter`) | pomiń ten plik |
| **All** | nadpisz ten i wszystkie kolejne bez pytania |
| **Older** | nadpisuj (bez dalszych pytań) tylko te pliki, których istniejąca wersja jest starsza |
| **None** | pomiń ten i wszystkie kolejne konflikty |
| **Abort** (`Esc`) | przerwij całą operację |

Katalogi są scalane z istniejącymi. Plik jest kopiowany najpierw do pliku tymczasowego i dopiero
po skopiowaniu w całości zastępuje istniejący, więc przerwanie nigdy nie niszczy nadpisywanego pliku.
Przy przenoszeniu katalogu pominięte pliki zostają w źródle, a usuwane są tylko katalogi, które się opróżniły.

## Struktura

```
src/DayCommander.Core/   logika bez UI: stan panelu, sortowanie, zaznaczanie, operacje na plikach
src/DayCommander/        interfejs Terminal.Gui: panele, pasek klawiszy, wiersz poleceń, podgląd, okna dialogowe
tests/DayCommander.Core.Tests/  testy jednostkowe (xUnit) dla DayCommander.Core
tests/DayCommander.UiTests/     testy interfejsu: prawdziwe okno w wirtualnym terminalu
```

```bash
dotnet test
```

Testy interfejsu uruchamiają `MainWindow` w wirtualnym terminalu ANSI z Terminal.Gui
(ekran 120×40). Wysyłają klawisze tak, jakby wpisywał je użytkownik (F5, Enter, Esc, Alt+F7…),
a potem sprawdzają tekst na ekranie i pliki na dysku. GitHub Actions uruchamia je na
`windows-latest` i `ubuntu-latest`. `WindowsTests` działają tylko na Windowsie: dyski,
`cmd.exe`, ścieżki z `\` i plik tylko do odczytu.

Te testy nie sprawdzają prawdziwej konsoli Windows. Kolorów, obsługi klawiszy w Windows
Terminal / conhost i uruchamiania Notatnika (F4) trzeba więc sprawdzić ręcznie na pliku
`DayCommander.exe` z ZIP-a w artefakcie `DayCommander-win-x64`.

## Wersja w Rust + ratatui

W katalogu [`rust/`](rust/) jest druga, niezależna implementacja DayCommandera w **Rust**
z biblioteką **[ratatui](https://ratatui.rs) 0.30** (i crossterm). Ma te same klawisze, menu F9,
kopiowanie i przenoszenie w tle z postępem, pytanie o nadpisanie, wyszukiwanie (Alt+F7),
podgląd F3 (tekst/hex), menu Options i skórki. Wbudowane skórki są te same, a własne
`*.json` są czytane z tego samego katalogu `skins`, co w wersji C#.
Tylko wersja Rust ma wyszukiwanie w podglądzie, wbudowany edytor i wyjście do katalogu z panelu (opisane niżej).

```bash
cd rust
cargo run --release -- [lewy_katalog] [prawy_katalog]
cargo test
```

Na Windows `cargo build --release` daje jeden plik `target\release\daycommander-rs.exe`
(ok. 2,5 MB, bez zależności; runtime C jest wkompilowany statycznie).

Różnice względem wersji C#:

- ustawienia są w osobnym pliku `settings-rs.json` (obok `settings.json`), więc obie wersje mogą działać jednocześnie;
- **historia poleceń** jest w osobnym pliku `history-rs.txt` (Ctrl+O, Alt+P / Alt+N / Alt+H działają tak samo jak w wersji C#);
- obsługa myszy: klik w menu, w pasek klawiszy i w pliki, dwuklik, kółko.

### Wyszukiwanie w podglądzie (F3)

**F7** lub `/` otwiera pole *Search for:* w górnym wierszu. Enter szuka od miejsca widocznego na ekranie
(bez rozróżniania wielkości liter), przewija do wyniku i podświetla go. **n** albo **Shift+F7** to następny
wynik, **N** poprzedni. Po dojściu do końca pliku szukanie wraca na początek (i mówi o tym w górnym wierszu).
W trybie hex (F4) szukane są bajty tekstu.

### Kopiowanie z podglądu (F3)

Tekst zaznacza się **myszą** (przeciągnięcie), **Shift+↓ / Shift+↑** (całe linie od góry ekranu,
także Shift+PgDn / PgUp) albo **Ctrl+A** (cały plik). **Ctrl+C**, **Ctrl+Insert** albo prawy przycisk myszy
kopiuje zaznaczenie do schowka systemu, a **Esc** je anuluje (drugie Esc zamyka podgląd).
Całe linie są kopiowane tak, jak są w pliku (z tabulatorami); w Markdown sformatowanym (F8) kopiuje się
to, co widać, więc tabelę w ramce można wkleić np. do maila.

Na Windows tekst trafia do schowka Windows. Na Linuksie i macOS jest wysyłany do terminala sekwencją OSC 52,
którą obsługuje większość terminali (Windows Terminal, iTerm2, kitty, WezTerm, Alacritty, foot, tmux
z `set -g set-clipboard on`). W wbudowanym edytorze Ctrl+C / Ctrl+X też kopiują do schowka systemu,
a Ctrl+V na Windows wkleja to, co skopiował inny program.

### Wbudowany edytor (F4)

F4 otwiera plik w edytorze wbudowanym, a **Shift+F4** pyta o nazwę i tworzy nowy plik.
Edytor obsługuje tekst UTF-8 i zostawia końce linii (LF albo CRLF), znacznik BOM i ostatni znak nowej linii tak, jak były.
Plików binarnych, większych niż 16 MB i w innym kodowaniu (np. Windows-1250) nie otwiera. Dla nich można ustawić
zewnętrzny program w *Options → Editor...* i wyłączyć edytor wbudowany w *Options → Configuration*
(*Use the built-in editor*); wtedy F4 uruchamia ten program jak wcześniej.

| Klawisz | Działanie |
|---|---|
| `F2` / `Ctrl+S` | zapis |
| `F10` / `Esc` | wyjście (przy niezapisanych zmianach pyta: *Save* / *Don't save* / *Cancel*) |
| `Shift+strzałki`, `Ctrl+A` | zaznaczanie, zaznacz wszystko |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | kopiuj / wytnij / wklej (schowek wspólny dla plików w jednej sesji; wklejanie z terminala też działa) |
| `Ctrl+Z` / `Ctrl+Y` | cofnij / ponów |
| `F7` / `Ctrl+F`, `Shift+F7` | szukaj, następny wynik |
| `F4` / `Ctrl+H` | zamień wszystkie wystąpienia (z rozróżnianiem wielkości liter, jeden krok cofania) |
| `F8` / `Ctrl+K` | usuń linię (albo zaznaczenie) |
| `Ctrl+G` / `Alt+L` | idź do linii |
| `Ctrl+←` / `Ctrl+→`, `Ctrl+Home` / `Ctrl+End` | słowo w lewo / w prawo, początek / koniec pliku |
| `F1` | lista klawiszy |

Enter zachowuje wcięcie linii, a Tab wstawia tabulator, jeśli plik już ich używa, w przeciwnym razie spacje (co 4 kolumny).
Kliknięcie myszą ustawia kursor, a kółko przewija.

### Kolorowanie składni i Markdown (F3, F4)

Podgląd i wbudowany edytor kolorują składnię według rozszerzenia pliku: Rust, C, C++, C#, Java,
Go, JavaScript / TypeScript, Python, PowerShell, cmd / bat, sh, SQL, JSON, TOML / INI, YAML,
XML / HTML / csproj, CSS, Markdown, Makefile i Dockerfile. Komentarze, napisy, liczby, słowa
kluczowe i typy dostają osobne kolory, dobrane do skórki (jaśniejsze na ciemnym tle, ciemniejsze
na jasnym, a w skórkach green i amber tylko jasność i pogrubienie). Komentarze blokowe
i napisy wielowierszowe są śledzone między liniami.

Pliki `.md` podgląd pokazuje sformatowane (w nagłówku `MD`):

* tabele są rysowane ramką `┌─┬─┐ │ ├─┼─┤ └─┴─┘` z kolumnami wyrównanymi według wiersza `|:---|---:|`,
* bloki kodu ```` ``` ```` są w ramce z nazwą języka u góry i kolorowane składnią tego języka,
* nagłówki są podkreślone (`═` dla `#`, `─` dla `##`), cytaty mają `│`, listy `•`,
* `kod`, **pogrubienie** i linki są pokazane bez znaczników (adres linku w nawiasie).

F8 przełącza między widokiem sformatowanym a źródłem. Szukanie (F7) działa na tym, co widać.

### Wyjście (F10) w katalogu z panelu

Po F10 konsola, z której uruchomiono DayCommandera, przechodzi do katalogu aktywnego panelu.
Program nie może sam zmienić katalogu procesu-rodzica, więc tuż przed wyjściem **wpisuje za użytkownika**
polecenie `cd` do konsoli (tak jak robi to np. Far Manager), dopasowane do powłoki, która go uruchomiła:

| Powłoka | Wpisane polecenie |
|---|---|
| cmd.exe | `cd /d "C:\katalog"` |
| Windows PowerShell, PowerShell 7 | `Set-Location -LiteralPath 'C:\katalog'` |
| bash, zsh, sh, ksh, dash | ` cd -- '/katalog'` (ze spacją na początku, żeby nie trafiło do historii przy `HISTCONTROL=ignorespace`) |
| fish | ` cd '/katalog'` |

Polecenie pojawia się przy znaku zachęty i wykonuje się samo. Nic nie jest wpisywane, gdy panel jest w tym samym
katalogu, w którym program uruchomiono, ani gdy rodzicem nie jest powłoka (np. start z Eksploratora albo z IDE).
Na Windows działa to w konsoli Windows i w Windows Terminal. Na Linuksie wymaga `TIOCSTI`, który od jądra 6.2
bywa wyłączony (`sysctl dev.tty.legacy_tiocsti=0`); wtedy DayCommander pisze o tym przy wyjściu i trzeba użyć `dc.sh`.
Wyłącza się to w *Options → Configuration → Shell follows the panel on exit (F10)*.

Bez wpisywania (np. gdy wolisz, żeby nic nie pojawiało się w historii poleceń) to samo robią skrypty:
DayCommander z opcją `--printwd PLIK` zapisuje przy wyjściu katalog aktywnego panelu do pliku,
a skrypt przechodzi do niego. Gdy program działa przez skrypt, nic nie jest wpisywane.
W paczce ZIP są gotowe skrypty, które trzeba trzymać obok `DayCommander-rs.exe`
(albo ustawić zmienną `DAYCOMMANDER_EXE` na pełną ścieżkę exe):

- **cmd.exe**: uruchamiaj `dc` (czyli `dc.cmd`) zamiast exe, np. po dodaniu katalogu z programem do `PATH`.
- **PowerShell**: `dc.ps1`, najwygodniej z aliasem w `$PROFILE`: `Set-Alias dc C:\Programy\DayCommander\dc.ps1`.
  Jeśli PowerShell blokuje skrypt pobrany z internetu, odblokuj go raz: `Unblock-File C:\Programy\DayCommander\dc.ps1`.
- **bash / zsh** (Linux, macOS): dopisz do `~/.bashrc` wiersz `. /ścieżka/do/rust/wrappers/dc.sh` i uruchamiaj `dcr`.

Skrypty są w [`rust/wrappers/`](rust/wrappers/). CI sprawdza `dc.cmd` i `dc.ps1` (w Windows PowerShell 5.1 i PowerShell 7)
na katalogu z polskimi znakami w nazwie, a także wpisywanie `cd` w cmd.exe, Windows PowerShell i PowerShell 7
uruchomionych bez skryptu.

Struktura: `src/app.rs` (stan i klawisze), `src/ui.rs` (rysowanie), `src/ops.rs` (kopiowanie,
przenoszenie, usuwanie w wątku), `src/editor.rs` (edytor), `src/viewer.rs` (podgląd), `src/panel.rs`,
`src/search.rs`, `src/skin.rs`, `src/settings.rs`.
Testy w `tests/ui.rs` sterują całym programem na wirtualnym terminalu (`TestBackend`) klawisz po klawiszu.

## Ograniczenia obecnej wersji

- Brak: wbudowanego edytora w wersji C# (jest w wersji Rust), menu użytkownika `F2`, pokazywania wyników wyszukiwania w panelu (*panelize*), archiwów, FTP/SFTP, konfiguracji kolorów i układu.
