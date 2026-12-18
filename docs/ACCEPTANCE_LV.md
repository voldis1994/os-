# NEURO-X GENESIS • Vienots Cursor uzdevums līdz GitHub piegādei

**Mērķis.** Voldis Windows 11 datorā lejupielādē vienu ZIP no GitHub Releases, izpako gatavu RAW IMG, ieraksta to USB un startē Sony VAIO VPCEH1L9E. Dators ļauj diagnosticēt aparatūru, nemainot iekšējos diskus. Īpašnieks var izvēlēties pilnu pārinstalāciju. Pēc USB izņemšanas OS startē no iekšējā diska, darbojas lokāli, apgūst jaunas zināšanas un pēc izslēgšanas tās atgūst. Lietotājam nekas nav jākompilē.

## 1. Atbildība un darba nepārtrauktība

Repozitorijs https://github.com/voldis1994/os- • PR https://github.com/voldis1994/os-/pull/6 • pārbaudītā galotne f924409af44eeb17a352732b0b40306c0dd2a90c. Bāzes Release usb-final-b96c2ae, avots b96c2ae6c2f751c8003090dbe6107cf219e9fcf1. Izmanto aktuālo turpinājumu ar visu kodu. Pārbaudi vēsturi un jau izdarītos labojumus. Nelieto tukšu main. Saglabā citu darbu un izsekojamas izmaiņas.

- Izlasi repozitorija instrukcijas, docs/MASTER_SPEC.md, docs/task/NEURO-X_CURSOR_FULL_TASK.md, TRACEABILITY.tsv un šo failu. Saglabā V1–V11 prasības. Šis uzdevums precizē regresijas, pieņemšanu un piegādi. Saglabā OS arhitektūru, x86-64 Legacy BIOS, Rust/ASM, JARVIS HUD, vietējo NX valodu un darbību bez LLM, Ollama, mākoņa AI vai gatavu atbilžu tabulām.
- Pirmajā commit saglabā šo uzdevumu docs/ACCEPTANCE_LV.md, testus tools/ un ilgtermiņa darba kārtību repozitorija AGENTS.md un Cursor projekta noteikumos. Neizdzēs esošos noteikumus. Izveido docs/STATUS.tsv ar prasības ID, statusu, kļūmes cēloni, testa komandu, rezultātu, pierādījumu ceļu un nākamo darbību. Katru prasību piesaisti testam. Šo matricu atjaunini pēc katra cikla.
- Dari darbu pats. Reproducē kļūdu, pievieno pastāvīgu testu, izlabo cēloni, palaid konkrēto testu un tad visu komplektu. Ja iepriekš strādājoša funkcija salūzt, labošana ietilpst šajā pašā uzdevumā. Neprasi lietotājam sagatavot nākamo kļūdu sarakstu. Neapstājies pie diagnostikas, plāna vai pirmā zaļā testa.
- Ja sasniegts sesijas limits, saglabā commit un docs/RESUME.md ar precīzu SHA, paveikto, kļūmēm un vienu turpināšanas komandu. Izveido atkārtojamu tools/verify_all.sh, kas atsāk pārbaudes un gala lēmumam veic tīru pilnu ciklu. Pēc atjaunošanas turpini no dokumentētā stāvokļa. CI izpilda pārbaudes. Koda labojumus veic Cursor aģents savas izpildes laikā. Ja trūkst aparatūras vai piekļuves, turpini visus neatkarīgos darbus, dokumentē konkrēto bloķētāju un neprasi atkārtot prasības.

## 2. Divas atkārtoti pierādītas kļūdas

Pievienots tools/test_usb_return.py. Python 3.11+, QEMU x86-64, SeaBIOS. Izpilde no repozitorija saknes ar jaunu rezultātu mapi katram skrējienam.

    python3 tools/test_usb_return.py artifacts/NEURO-X_GENESIS_INSTALL.img out/usb-return-001

Pirms labojuma izmanto kontroles IMG ar SHA256 45faa4fd06ac2a7e3ea329959660e87fdcda8704c944928a7edbd78456c6ff8b. Skati evidence/PR6/result.json un septiņus žurnālus. Reāla QEMU 10.0.13 pārbaude ar 512 MiB RAM, USB UHCI, 256 MiB virtuālo AHCI disku un izslēgtu tīklu. Abos USB atkārtotās palaišanas gadījumos SHA mainījās. Pēc tīras instalācijas vecajos atmiņas slotos saglabājās unikāls testa vārds.

**A. Live raksta diskā, ja datorā jau ir NX.** kernel/src/persist.rs izvēlas pirmo piemēroto NIXN/MNXN. Bootloader nodod BootInfo ar starta nesēja lomu, formāta versiju un instalācijas ID. Pārbaudi, ka Installed režīma ID sakrīt ar vienu konkrētu ierīci un nodalījuma robežām. RAM esošs kodols, BIOS numurs, diska modelis vai marķieris vieni paši to nepierāda. USB instalatora startam vienmēr Live. Neskaidra identitāte vai klons nozīmē tikai lasīšanu. Neatver svešu faktu krātuvi. Neformatē žurnālu automātiski.

- Aizsardzība attiecas uz disk::write_sector, ATA, AHCI, inicializāciju, žurnālu, profiliem, komandu !learn, learn page, kļūdu saglabāšanu un testiem. Izmanto pārbaudītas robežas, rakstīšanas tiesības konkrētam apgabalam un skaitītājus zemākajā I/O slānī. Live pirms apstiprināšanas atļauti tikai RAM ieraksti. Pierādi nulli diska rakstīšanas mēģinājumu un nemainīgu visa diska SHA. Izņēmums ir vienreizēja autorizēta instalācija tikai izvēlētajā mērķī.
- Atkārto ar tukšu disku, iepriekš instalētu NX, izņemtu mērķa boot kodu, divām atšķirīgām NX instalācijām, klonētu ID un apmainītu disku secību. Pārbaudi fiziskās tastatūras ceļu QEMU un atsevišķi COM1. Ražošanas režīmā nepieļauj nekontrolētu seriālu dzēšanu.

**B. Pēc tīras pārinstalācijas atgriežas iepriekšējie fakti.** Piešķir jaunu unikālu instalācijas ID. Sasaisti ar to datu galvenes, faktus, indeksus, pieredzi, kontrolpunktus un profilus. Inicializē abas vecās faktu kopijas un žurnālu tikai apstiprinātajā mērķī. Vecā informācija nedrīkst parādīties arī tad, ja bojāta jaunā primārā kopija. Pilna pārinstalācija nav drošas datu iznīcināšanas garantija. Atjauninājumā saglabā ID un lietotāja datus, ar atgriešanos pie iepriekšējās derīgās versijas.

- Pievienotais tests izmanto pašreizējo konsoli, PR #6 žurnālu formātu, 832 sektoru testa kopiju un NXMF slotus. Pārejot uz jaunu formātu, atvasini robežas no manifesta. Papildini testu ar semantisku pārbaudi — pēc parasta restarta unikālais fakts ir pierādāms, pēc atjauninājuma saglabājas, pēc tīras instalācijas ir Unknown. Ja arī tukšu krātuvi ielādē no diska, aizstāj teksta pārbaudi ar faktisku ierakstu skaita un vaicājuma pārbaudi. Nedrīkst iegūt PASS, izņemot saglabāšanu vai bloķējot komandas. Saglabā pozitīvos un negatīvos scenārijus.

## 3. Pabeidz instalatoru un atkopšanu

| Tests | Obligāts rezultāts |
|---|---|
| Diska atlase | Ekrānā avots, mērķis, modelis, ietilpība, identifikatora beigas, nodalījumi un brīdinājums. Nav noklusēta mērķa. Aizliegts pārrakstīt avotu un citas ierīces. Atkārtoti salīdzini identitāti pirms pirmā raksta. |
| Atcelšana | Esc, cancel, tukšs Enter, cits teksts, cits numurs, kanāla vai diska maiņa anulē abus dialogus. Vēlāks ERASE vai ERASE-GPT nedrīkst rakstīt. Testē arī Console KeyEvent::Enter ceļu, kur tukša rinda neizsauc dispatch. |
| MBR un GPT | Pārbaudi abu GPT galveņu un tabulu CRC, ģeometriju, aizsargājošo MBR, diska beigas un sektoru izmēru. Atbalstītam GPT papildu apstiprinājums. Bojātu, hibrīdu, par mazu vai neatbalstāmu izkārtojumu noraidi pirms pirmā raksta. |
| Instalācija | E820 rezervēta nemainīga avota kopija, pārbaudīts manifests un SHA-256. Nekopē mainīgo kodolu. Pārbaudi visu rakstīto saturu pret neatkarīgu etalonu, izveido MBR aktivizācijas soli pēdējo. Neignorē nevienu flush kļūdu kernel/src/installer.rs. |
| Pārrāvumi | Injekcija pirms un pēc katra kritiska raksta, vidus sektora bojājums, nepilns lasījums un flush kļūda. Nekāds COMPLETE pēc kļūmes. Atkopšana no USB un skaidrs ziņojums ekrānā. |
| Sāknēšana | USB Mass Storage → SATA/AHCI un IDE. Pēc USB izņemšanas trīs jaunas VM tikai ar mērķa disku. Pārbaudi ekrānu, komandu atbildes, faktus un restartu skaitu. Neizmanto ārēju kodola ielādi. |
| Stabilitāte | 100 tukši Enter, help, ilga taustiņa turēšana, UTF-8 un gara ievade. Testē bez NIC, bez DHCP, bez DNS un normālā tīklā. Pārbaudi reakcijas laiku, vienu startu, kļūdu reģistru un heap izmaiņas ilgstošā slodzē. |

Visiem aģenta instalācijas testiem izmanto tikai jaunus pagaidu virtuālos diskus. Fiziskās ierīces pārinstalāciju veic īpašnieks pēc rezerves kopijas. Nodrošini atsevišķu lasīšanas diagnostiku uz VAIO ar PCI, E820, disku, grafikas, tastatūras un tīkla vadības informāciju. Neliec lietotājam akli izvēlēties disku 0 vai 1.

## 4. Atmiņa, pašmācīšanās un internets

1. Novērs 4 084 baitu faktu un fiksēto 10 048 žurnāla lapu robežu. Izmanto segmentus pēc pieprasījuma, indeksus, kontrolpunktus un tikai aktīvo datu kešatmiņu. Aizstāj fiksēto 32 MiB heap ierobežojumu ar E820 balstītu lapu pārvaldību atbilstoši pieejamajam adrešu telpas kartējumam. Mēri faktisko patēriņu HUD, pārbaudi atbrīvošanu un fragmentāciju. Pilna diska vai RAM gadījumā nedrīkst zaudēt iepriekš apstiprināto stāvokli.
2. Atkopšana pēc bojātas pirmās vai otrās metadatu kopijas, bojāta vidus ieraksta, nepabeigta gala un pazuduša flush. Testē vecā formāta migrāciju. Pārbaudi vismaz 64 KiB faktu un 20 000 pieredzes notikumu pašā OS, pēc aukstā starta salīdzini saturu un izcelsmi. Tie ir pieņemšanas slodzes mērķi, nevis jauni ietilpības limiti.
3. Atsevišķi glabā faktus, pieredzi, hipotēzes, secinājumus un labojumus. Saglabā avota izcelsmi un atkarības. Atsaukts fakts maina tikai atkarīgos secinājumus. Pierādi Supported, Refuted, Conflict un Unknown, arī pēc izslēgšanas. Savieno NX iekšējo valodu un V1–V11 funkcijas ar īsto OS ievades un atbildes ceļu.
4. Pieslēdz observe pārbaudītiem darbību rezultātiem. Izolē !exp-bench no lietotāja krātuves. Pirmais mācību uzdevums ir izvēlēties precīzāku informācijas avotu pēc jautājuma konteksta. Pirms rezultāta saglabā prognozi. Vāc novērojumus par abām iespējām. Vērtē atbildi pret neatkarīgu faktu etalonu. Paša prognoze, virsraksts un HTTP 200 nav pareizības pierādījumi.
5. Pilns cikls operētājsistēmā — iepriekš neredzēts jautājums latviski, nezināmais, izpētes rinda, lapas teksta apguve, neatkarīgu avotu pārbaude, konflikts, pamatota atbilde, labojums, pārstartēšana bez tīkla un atgūta atbilde. Atdali mācību un iepriekš neredzētos pārbaudes datus. Salīdzini ar fiksētu izvēli, ziņo pareizos, kļūdainos, nezināmos un veco zināšanu saglabāšanu. Saglabā iepriekšējo versiju, ja jaunā pasliktina rezultātu. Sintētiskais 10 000 tests viens pats neapstiprina šo prasību.
6. Tīkla darbības nedrīkst aizturēt ievadi. Izmanto ierobežotus soļus ar monotoniem termiņiem. Testē ARP, DHCP, DNS, ICMP, TCP, HTTP un pilnu HTTPS ar uzticamu laiku, sertifikātu ķēdi, domēna pārbaudi un nederīga sertifikāta noraidīšanu. Pārbaudi teksta, saišu, pāradresāciju un attēlu apstrādi, izolē saturu no disku un sistēmas komandām. Nošķir lokālo testu no publiskā tīkla.
7. WiFi AR9285 ir kandidāts. Pārbaudi PCI identitāti, ievies atbilstošo draiveri, pieslēgšanos, profila aizsardzību un atkārtotu savienošanos. Testa draivera un fiziska VAIO rezultātus uzskaiti atsevišķi. Neizdomā aparatūras mērījumus. Neatbalstīts WiFi nav PASS.

## 5. Pastāvīga automatizācija un izlaiduma bloķēšana

- Ievies .github/workflows/verify.yml katram push un PR, arī manuālai palaišanai. Izmanto fiksētas rīku versijas, tīru checkout, unikālus darba katalogus un vienu būvētu IMG. CI nedrīkst atjaunot vecus testa rezultātus no keša. Ja repozitorija tiesības ļauj, padari pārbaudi obligātu apvienošanai. Neatkarīgi no tā publicēšanas darbplūsmai obligāti jāgaida sekmīga pārbaude tieši attiecīgajam SHA. PR kodam nepiešķir publicēšanas tiesības.
- Saglabā esošos 74+5+2 Rust testus, testē no_std, etalonus un repo tools/probe_release.py. Papildini ar šajā komplektā esošajiem testiem. Neliec testiem klusējot iziet pie tukša žurnāla, nesaņemtas komandas, TIMEOUT, SKIP vai izlaista soļa. Neatstāj obligātajiem testiem ignorētu kļūdu statusu. QEMU apturi tikai pēc rezultāta pārbaudes. Noraidi hardcoded PASS. Pārbaudi testa jutību, atkārtojot uz zināmās kļūdainās versijas.
- Uzraksti adapteri, kas no īstajām testu izejām ģenerē report.json. Pievienotais tools/require_results.py pārbauda pilnīgumu un kontrolsummas, tas neaizstāj testus. Python 3.11+. Izsauc to no tools/verify_all.sh un no uzticamās publicēšanas darbplūsmas. Testu ID iegūsti ar --list. Fiksē šo minimumu, drīkst pievienot jaunus testus. Neļauj algoritmam ģenerēt PASS tikai no ID saraksta.

    python3 tools/require_results.py --list
    python3 tools/require_results.py out/report.json out/NEURO-X_GENESIS_INSTALL.img "$SOURCE_SHA" "$RUN_ID"

JSON laukiem source_sha, run_id un img_sha256 jābūt virknēm. hardware ir NOT_RUN vai HARDWARE_VERIFIED. tests ir masīvs, katrā ierakstā ir id, status, command, log un log_sha256. Pievieno ilgumu, rezultātu, izmantoto attēlu un testa mērķi. Žurnāla ceļš relatīvs pret report.json mapi. HARDWARE_VERIFIED prasa arī testa vaio fizisko pierādījumu. Pārbaudi trūkstošu testa ID, izmainītu žurnālu, nepareizu SHA un izlaistu testu. Katrai kļūmei jāaptur publicēšana.

## 6. Vienīgais lietotāja lejupielādes ceļš

1. Izņem novecojušo artifacts/NEURO-X_GENESIS_USB_FINAL.zip un maldinošās kontrolsummas no aktuālā zara, saglabājot vēsturi. Atzīmē agrākos nederīgos laidienus kā aizstātus dokumentācijā. README sākumā norādi vienu pārbaudītu versijotu GitHub Releases lejupielādi un ierobežojumus latviski.
2. Izveido vienu NEURO-X_GENESIS_USB_FINAL.zip. Saknē viens NEURO-X_GENESIS_INSTALL.img, START_HERE_LV.txt, SHA256SUMS.txt, BUILD_INFO.txt, TEST_REPORT_LV.md, HARDWARE_REPORT.txt, KNOWN_ISSUES_LV.md un logs/ ar summary.txt un īstajiem pierādījumiem. BUILD_INFO ietver pilno avota SHA, IMG baitu skaitu un SHA256, rīku versijas. Publicē ārējo ZIP SHA256. Nesajauc pirmkoda ZIP ar instalatoru.
3. Instrukcija Windows 11 — izpakot, Get-FileHash, izvēlēties pareizo USB pēc izmēra, RAW/DD attēla ieraksts un pārbaude, Windows formatēšanas pieprasījuma noraidīšana, VAIO Legacy BIOS, Live diagnostika, rezerves kopija, apstiprinājums ar datu zaudēšanas brīdinājumu, USB izņemšana, pirmais starts un atkopšana. Nekādu kompilēšanas darbību īpašniekam.
4. Sākumā pārbaudi kandidāta ZIP ar repo tools/check_release.py. Pārbaudi CRC, vienu IMG un precīzu baitu sakritību ar testēto būvējumu. Archive testa pierādījumu un gala report.json turi ārpus aizvērtā ZIP, lai neveidotu pašatsauci. GitHub Releases melnrakstā augšupielādē tos pašus baitus, lejupielādē un testē. Pēc visu obligāto pārbaužu izturēšanas publicē versijotu laidienu, atkārtoti lejupielādē no lietotājam paredzētās saites un atkārto identitātes, USB → AHCI, atkārtota USB starta, tīras pārinstalācijas un zināšanu atgūšanas testus. Neveiksmes gadījumā neatzīmē par stabilu, atsauc kļūdaino kandidātu un turpini ciklu. Nepārbūvē IMG pēc testiem.
5. Ja datu aizsardzība vai instalācija neiztur, neizdod instalējamu FINAL. Ja vajag fiziskās ierīces informāciju, sagatavo atsevišķu skaidri marķētu, tikai lasāmu diagnostiku ar atspējotu rakstīšanu. Ja drošība pārbaudīta, bet daļa funkciju nepabeigta, norādi kandidāta statusu un precīzus ierobežojumus. Virtuālā pārbaude pati par sevi neapstiprina fizisku saderību. Nekad nedod veco ZIP kā aizstājēju.
6. Gala ziņojumā vispirms dod pārbaudīto tiešo GitHub saiti, pēc tam versiju, avota SHA, ZIP un IMG SHA256, PR, testu žurnālus, reālo VM un VAIO statusu un neatrisinātos jautājumus. Ja konkrēts ārējs šķērslis liedz publicēšanu, nosauc tieši to un saglabā reproducējamu turpinājumu. Nejautā lietotājam, kādi uzdevumi vēl jāveic, ja tie jau ir šeit.
