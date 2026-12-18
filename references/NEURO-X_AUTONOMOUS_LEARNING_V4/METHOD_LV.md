# NEURO-X AUTONOMOUS LEARNING V4

## Mērķis
Pārbaudīt, vai V3 loģikas kodols no iepriekš nezināma mērķa var pats noteikt meklējamo jēdzienu, iegūt faktus, sekot klasifikācijas saitēm un saglabāt pierādījumus kompaktā NX atmiņā. Bez LLM, AI API un JSON.

## Atkārtošana
Python 3.9+ (ieteicams 3.11+) un NumPy (V2 moduļa atkarība). Izpildīt `python test_v4.py` no šīs mapes. Tas ielādē sākotnējo V3 atmiņu, nofiksē sēklu 842614, ģenerē kontrolētus uzdevumus, sāk lokālu HTTP serveri, apstrādā uzdevumus un izslēdz serveri. `python test_v4.py --offline` pārbauda saglabāto V4 atmiņu jaunā procesā bez servera. Netiek rakstīts fiziskā diskā ārpus parastas failu sistēmas. Nav bootējams OS attēls.

## Darbības algoritms
1. No kontrolēta teikuma iegūst subjektu, attiecību, objektu un polaritāti.
2. Vaicā sākotnējai V3 atmiņai. Ja statuss jau zināms, V4 to nemeklē no jauna; automātiska zināmu faktu pārskatīšana nav realizēta.
3. Nezināma mērķa gadījumā izveido subjektu rindu. HTTP GET /facts?subject=... iegūst tikai konkrētā subjekta apgalvojumus. Atbildes formāts ir TSV. Serveris nezina mērķi, atbildi vai testa pareizo rezultātu.
4. Katru atbildes rindu apstrādā V3 parseris, reģistrē apgalvojumu un tā avotu. Vienādi avotu grupas marķējumi nav neatkarīgs apstiprinājums.
5. Ja vajadzīgs tipa vai īpašības secinājums, no tiešiem neapstrīdētiem pozitīviem tipa savienojumiem izveido nākamos meklēšanas subjektus. Apmeklē katru ne vairāk kā vienu reizi; budžets 16 subjekti vienam mērķim. Meklēšanas kļūda neatbilst noliegumam.
6. V3 loģikas noteikumi: tipa saišu transitivitāte un universālas pozitīvas īpašības pārnese uz apakštipu. Tiešas negatīvas liecības bloķē attiecīgo pozitīvo premisu. Nav pilnvērtīga pirmās kārtas loģika vai pretrunu atrisinātājs.
7. Rezultāts: SUPPORTED, REFUTED, CONFLICT vai UNKNOWN. Statusi atspoguļo atmiņas pierādījumus, nevis absolūtu patiesību. Pierādījumu grupas atgriež V3. Saglabā native NXL3/NXM2 struktūru, varint kodējumu, SHA-256 integritāti. V4 izmanto V3 savietojamu atmiņas formātu; V4 apzīmē meklēšanas slāņa versiju.
8. V3 matemātiskais vilnis: divi ortogonāli Walsh kanāli. W[i] = p*h1[i]+n*h2[i], p,n = pozitīva/negatīva pierādījuma esamība. Korelējot ar kanālu, atgūst p,n. Pikseļa vērtība = 255*p vai 255*n, impulss = p vai n. Šīs ir digitālas viena stāvokļa reprezentācijas, nevis reāli strāvas mērījumi. Viļņi nav secinājumu aprēķina dzinējs.

## Datu izcelsme
WEB_FACTS.tsv satur manuāli sagatavotus, īsus kontrolētas latviešu valodas faktus, kas balstīti uz norādītajām NASA, NOAA, USGS un Python dokumentācijas lapām. Avotu tekstu automātiska interpretācija nav pārbaudīta. Ārējs HTTPS mēģinājums uz NASA no testa procesa neizdevās DNS kļūdas dēļ. Tāpēc pats aģents izmantoja lokālo HTTP serveri ar avotu faktu kopijām, nevis dzīvo internetu. Avotu grupas ir manuāli norādītas; uzticamība netiek automātiski vērtēta. Sintētiskie fakti ir izdomāti; tos nedrīkst integrēt īstā zināšanu atmiņā. V4 atmiņa ir laboratorijas momentuzņēmums, nevis ražošanas zināšanu datubāze.

## Rezultāti un ierobežojumi
RESULTS.txt satur faktiskā izpildījuma izvadi; TRACE.tsv satur katru mērķi, statusu, meklējumu secību (subjekts, saņemto rindu skaits, jaunas saites, statuss), un pierādījumu avotu grupas. TASKS.tsv ir ārējā testa vērtēšanas atslēga, aģents to nelasa. TEST_CORPUS.tsv ir servera fakti, nevis mērķu atbildes. 132 sākotnēji nezināmi mērķi; 120 sintētiski un 12 ar tīmekļa avotu faktiem. Visi 132 atbilda gaidītajam rezultātam; 132 atkārtoti pārbaudīti bez tīkla jaunā procesā. Tika saglabāti sākotnējie 32635 mezgli un 319600 asociāciju saites. Jaunie mezgli ir galvenokārt loģisko terminu identitātes un nav bioloģiski neironi. Jaunas asociāciju svaru apmācības šajā testā nav: tiek pievienotas loģiskās saites. CPU/RAM mērījumi un fizikāli impulsi nav šīs versijas testa priekšmets. Testa uzdevumi un noteikumi ir kontrolēti, tādēļ rezultāts nav vispārēja intelekta pierādījums.

## Nākamā integrācija
Rust no_std kodolā jāievieš atmiņas formāts, drošs robežu pārbaudītājs, diska draiveris, tīkla steks un HTTPS, pēc tam avotu dokumentu automātiskas interpretācijas modulis ar izcelsmes pārbaudi. V4 nav mainījis lietotāja GitHub repozitoriju un nav instalēts datorā.
