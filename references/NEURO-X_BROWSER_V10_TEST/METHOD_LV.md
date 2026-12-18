# NEURO-X Browser V10 — reproducējams eksperiments

## Ko tieši izveidoja sistēma
V9 tipizētais plānotājs (`planner.py`) saņem darbības mērķi un pieejamo ievadu tipus. No tukšas šī eksperimenta operāciju vārdnīcas tas pa HTTP pieprasa trūkstošos tipus no lokāla kataloga un rekursīvi kombinē operācijas. Izveidotais NXB1 baitu kods ir `generated/`. Visas trīs programmas tiek izpildītas ar V9 instrukciju mašīnu (`nxvm.py`). Python primitīvus, HTML parseri, GUI, tipu katalogu un testus uzrakstīja asistents. Tas nav autonomi uzrakstīts HTML/JS dzinējs un nav publiskas dokumentācijas patstāvīga apguve.

## Palaišana
Nepieciešams Python 3 ar Tk (Windows standarta Python instalācijā parasti iekļauts). Nav nepieciešams pip, LLM, AI API vai Chromium.

- GUI: `python browser.py --gui` vai `START_BROWSER.bat` (Windows).
- Publisko vietņu tests: `python browser.py https://www.google.com https://www.facebook.com https://www.wikipedia.org`.
- Pilnais tests: `python test_browser.py` (ar grafisko vidi un openssl PATH). Linux bez monitora: `xvfb-run -a python test_browser.py`.
- Adreses lauks pieņem HTTP/HTTPS; bez shēmas izmanto HTTPS. Atver jaunu cilni, aizver atlasīto cilni, aizstāj aktīvās cilnes adresi vai klikšķina uz HTML saites.

## Arhitektūra un robežas
Python urllib un sistēmas DNS, TCP/IP, TLS nodrošina tīkla transportu. Sertifikātu pārbaude ir ieslēgta. HTMLParser izdala virsrakstu, redzamo tekstu un HTTP(S) saites. JavaScript netiek izpildīts, CSS netiek renderēts, nav attēlu/video, formu iesniegšanas, sīkdatņu sesiju vai autentifikācijas. 2 MB atbildes izmēra limits. GUI tīkla darbības ir sinhronas, tāpēc gaidošs DNS vai serveris var īslaicīgi bloķēt GUI. Tīkla pieprasījumi nav pilnīga bare-metal OS realizācija. Kļūdu lapas tiek glabātas cilnēs; nepareizi formatēta adrese var radīt VM izņēmumu pirms cilnes atvēršanas. Atver tikai adreses, kurām uzticies; šis nav izolēts drošs vispārējās lietošanas pārlūks.

## Rezultāti
`RESULTS.txt` satur 23 kontrolētu pārbaužu rezultātus (arī grafiskās saskarnes un sertifikātu pārbaudes). `PUBLIC_RESULTS.tsv` ir tiešo publisko HTTP(S) mēģinājumu diagnostika; DNS kļūdas dēļ netika sasniegts ne TCP savienojums, ne TLS, ne HTTP. Tas nav pierādījums, ka vietnes nestrādā. JS-only vietne ar HTTP 200 demonstrē atsevišķu pārlūka dzinēja ierobežojumu.

## Atmiņa
`BASE_V9.nxm` ir iepriekšējā atmiņa; `NX_MEMORY_BROWSER.nxm` satur to baits baitā, papildus 5 operāciju aprakstus, 3 programmas un kontrolsummu. V9 `NXP9` konteiners izmantots arī šajā eksperimentā, JSON nav. Tas nepierāda visu V9 funkciju atkārtotu regresiju — pārbaudīta baitu vienādība un pārlūka programmu atkārtota ģenerēšana. GitHub un faktiskā OS nav mainīti.
