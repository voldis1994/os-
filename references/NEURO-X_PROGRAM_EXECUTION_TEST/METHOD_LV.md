# NEURO-X GENESIS — Programmēšanas tests (V8 papildinājums)

## Mērķis
Pārbaudīt, vai mērķorientēts plānotājs var atrast elementāru operāciju aprakstus, no tiem salikt jaunu NX programmu, izpildīt tās instrukcijas un reāli izmainīt testa failus vai izvadīt tekstu. Neviena pilna uzdevuma programma nav iekodēta plānotājā. Uzdevuma prasības ir strukturētas tipu birkas, nevis brīvs cilvēku valodas teksts.

## Kā palaist
Python 3, tikai standarta bibliotēka. Izpakot ZIP un palaist `python3 test.py`. Windows: `py -3 test.py`. Testa rezultāti parādās terminālī; `RESULTS.txt` satur šeit faktiski iegūto izpildi. Pēc tam `python3 reload.py` pārbauda saglabāto atmiņu. Piemērs: `python3 nxvm.py generated/hello.nxb "text='Hello World'"`. Failu programmas jāpalaiž izolētā testa direktorijā ar lokāliem ievades failiem; ceļi ir tikai failu nosaukumi bez mapēm. Programmas neizmanto čaulas komandas.

## Uzbūve
- `planner.py`: rekursīvi meklē operācijas, kas var nodrošināt mērķa tipu. Tās ieejas kļūst par apakšmērķiem. No kandidātiem izvēlas īsāko instrukciju virkni. Sākumā nav zināmu operāciju. Meklēšana notiek ar īstiem HTTP GET pieprasījumiem uz lokālu dokumentācijas indeksu.
- `catalog.tsv`: 25 cilvēka sagatavotas elementāru operāciju semantiskās kartes, balstītas Python dokumentācijā. Tās satur nosaukumu, ieejas tipus, izejas tipu, dokumentēto simbolu un avota ID. Nav pilnu mērķprogrammu. Tipu nosaukumi un operāciju funkcijas ir iepriekš definēti. Piemēram, rank_counts jau realizē kārtošanu pēc biežuma un vārda; sistēma pati nerada šīs primitīvās funkcijas.
- `nxvm.py`: izpilda NXB1 steka baitu kodu. INPUT ielādē parametru; CALL izsauc atļautu hosta operāciju ar norādīto argumentu skaitu. Hosta adapteri izmanto Python, Counter, hashlib un zlib. Nav LLM, eval vai koda, kas akli kopēts no tīmekļa. `generated/*.nx` ir lasāma paša plānotāja ģenerēta instrukciju forma, `*.nxb` ir faktiski izpildīts binārais kods.
- `test.py`: atsevišķs pārbaudes mehānisms. 7 atrisināmi mērķi, 1 neatbalstīts, 40 ievades katrai programmai. Nejaušas ievades un gaidītos rezultātus plānotājs nesaņem. Reāla stdout un failu satura pārbaude, ievades failu integritāte. Katrs gadījums jaunā direktorijā; 280 testus izpilda vienā VM procesā; Hello World papildus jaunā procesā. Pirmais mēģinājums ar 280 atsevišķiem procesiem pārsniedza laika limitu, tāpēc pārgāju uz vienu VM procesu. Fiksēts seed reproducējamībai.
- `NX_MEMORY_PROGRAMMING.nxm`: NXP9 galvene (magic, vecās atmiņas garums, papildinājuma garums, SHA-256), sākotnējā V8 atmiņa, operāciju ieraksti un ģenerētās programmas ar garumiem. Bez JSON. V8 saglabāta baits baitā; 9216 V8 vaicājumu atkārtoti izpildīti ar oriģinālo V8 interpreteru. Jaunās programmas pēc restartēšanas pārģenerētas no atmiņas bez tīkla un salīdzinātas baitu līmenī. V8 formulas nav izmantotas jaunā plānotāja izveidē: tā ir jauna, blakus integrēta spēja, nevis pierādījums, ka V8 pati izveidoja plānotāju.

## Internets
Tiešais HTTPS pieprasījums no testa vides neizdevās DNS kļūdas dēļ. Oficiālās dokumentācijas lapas tika pārbaudītas ārēji ar tīmekļa meklēšanu, pēc tam manuāli sagatavots lokālais katalogs. `live_catalog.py` ir papildu nevalidēts live režīms: `python3 live_catalog.py`. Tas patstāvīgi pieprasa zināmās oficiālās lapas, meklē vajadzīgos dokumentēto operāciju nosaukumus un veido plānus tikai tad, ja tie atrasti. Tas nav vispārējs tīmekļa meklētājs, neprot pats izveidot tipu kartējumu no neapstrādāta teksta un neizpilda programmas; to paredzēts pārbaudīt atsevišķi tīklam pieejamā datorā.

Dokumentācijas avoti:
- https://docs.python.org/3/library/functions.html
- https://docs.python.org/3/library/pathlib.html
- https://docs.python.org/3/library/stdtypes.html
- https://docs.python.org/3/library/collections.html
- https://docs.python.org/3/library/hashlib.html
- https://docs.python.org/3/library/zlib.html

## Ierobežojumi
Hosta Python VM, nevis neatkarīgs bare-metal NEURO-X kodols. Nav tiešas aparatūras vai fizisku impulsu apstrādes. Neprot no tukšas atmiņas izdomāt patvaļīgu algoritmu vai nolasīt neierobežotu programmēšanas dokumentāciju. Datu un izpildes atļaujas ierobežotas uz testa failiem. Šis ir kompozicionāls programmu ģenerēšanas eksperiments; ne vispārīgas programmēšanas spēju pierādījums. Nākamā pārbaude: atklāt operāciju semantiku no nestrukturēta teksta, pašam sintezēt ciklus un nosacījumus, un darbināt NXB1 Rust no_std VM ar NX-BASE aparatūras saskarnēm.
