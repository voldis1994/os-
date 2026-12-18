# NEURO-X NATIVE LOGIC V3

## Mērķis
Pievienot loģikas slāni esošajam NXM2 asociāciju tīklam, neizmantojot JSON, LLM vai AI API. Šī versija ir hosta prototips, nevis bootējama OS. V2 atmiņas bloks ir iekļauts komplektā; tā esošie vārdu ID un asociāciju savienojumi tiek saglabāti. Jaunie loģikas savienojumi ir simboliskas relācijas ar avotu atsaucēm, nevis fizioloģiski neironi.

## Atkārtošana
Nepieciešams Python 3.10+ un NumPy (V2 modulis). No izpakotā direktorija: `python test_logic.py`. Tas atjauno NX_SMALL.nxm, NX_MEMORY_V3.nxm un RESULTS.txt. Testa komanda pārraksta tikai šos testa failus, nevis BASE_V2.nxm. Atsevišķa procesa vaicājums: `python nx_logic.py NX_MEMORY_V3.nxm "Zeme ir planēta" "Zeme riņķo ap Sauli"`. Izvade: statuss, pozitīvo un negatīvo pierādījumu avotu grupu kopas, tiešo avotu grupas un signāla stāvoklis. INPUT.tsv ir testa ievade, nevis kodola ilgtermiņa atmiņa.

## Iekšējā valoda
Vārdiem un daudzvārdu jēdzieniem ir nemainīgi veseli ID; loģikas saite (a, relācija, b, polaritāte) un avotu ID kopa. Relāciju kodi: 0 tipa saite (ir/nav), 1 īpašība (piemīt/nepiemīt), 2 skaidri universāla īpašība (katram ... piemīt/nepiemīt), 3 riņķo ap/neriņķo ap. Gramatika ir apzināti ierobežota, piemēram, `Katram debess ķermenis piemīt masa` un `Zeme piemīt masa` ir kontrolētās valodas formas, nevis dabiski locīti latviešu teikumi. Locījumi, sinonīmi, divdomība, sarežģīti teikumi, skaitliskie apgalvojumi un patvaļīgs tīmekļa teksts vēl netiek droši interpretēti. Dažus neatbalstītus teikumus parseris noraida; tas negarantē visu kļūdaino ievadu atpazīšanu.

## Secināšana un pārbaude
- Pozitīva tipa saite ir transitīva. Ja A ir B un B ir C, var secināt A ir C. Ievadītā tipa saite nozīmē tieši šo semantiku; ne katrs dabiskās valodas 'ir' ir transitīvs.
- Ja A ir B un katram B piemīt C, secina A piemīt C. Parasta īpašība netiek mantota. Negatīvas universālas saites var saglabāt, bet tās netiek izmantotas secināšanai V3.
- Tieši apstrīdēts pozitīvs priekšnoteikums netiek izmantots tālākai secināšanai. Pēc jauna apgalvojuma secinājumi tiek aprēķināti no jauna. Konflikts nerada nesaistītus secinājumus.
- SUPPORTED = atbalsts vaicājumam, nav pretēja pierādījuma; REFUTED = tikai pretējs pierādījums; CONFLICT = abi; UNKNOWN = neviens. Tie nav ārējās pasaules patiesības vērtējumi. Pierādījumu minimālās avotu grupu kopas apvieno pa secinājumu ķēdi. Avotu kopiju grupas norāda ievades veidotājs; sistēma pati nevar noteikt avotu uzticamību/neatkarību. Pilni secinājumu ceļi nav saglabāti; tos varētu papildināt nākamajā versijā. Daudz neatkarīgu ceļu var radīt kombinatorisku izaugsmi.

## NX-MEMORY V3
Viens NXL3 binārs bloks: little-endian galvene (magic, V2 apjoms u64, loģikas daļas apjoms u64, SHA-256 no satura), NXM2 bloks ar kopīgu vārdnīcu un esošajām asociācijām, loģikas bloks (varint avotu skaits, UTF-8 avota un grupas nosaukumi ar varint garumiem, varint faktu skaits, sakārtoti faktu ID un polaritāte, avotu saraksti). Secinājumi tiek atvasināti no saglabātiem faktiem pēc vajadzības; kešatmiņa netiek serializēta. SHA-256 pārbauda nejaušu bojājumu, ne autentiskumu. Hosta adapteris izmanto fsync un atomisku faila aizvietošanu. Nav testēta strāvas atslēgšana, raw SSD vai bare-metal draiveris.

## Signāli
Divi ortogonāli 16 paraugu Walsh kodi reprezentē pierādījuma esamību katrā polaritātē. Vilnis ir w[i]=a*h1[i]+b*h2[i], a,b ir 0 vai 1. Korelācija ar katru kodu atjauno a,b. Pikseļu intensitāte 255*a un 255*b, impulsi a,b. Signāli netiek saglabāti papildus; tie atspoguļo loģiskā vaicājuma stāvokli, nevis unikālu katra fakta fizisku vilni. Elektriskās strāvas, skaļruņa un ekrāna aparatūra nav testēta; digitāla simulācija.

## Testu robežas
21 manuāli veidota ievade ar 19 atšķirīgiem polarizētiem apgalvojumiem; 20 vaicājumi. Avoti A, A-copy, B, C ir sintētiski, ne reāli interneta avoti. 1000 mākslīgas ķēdes ar 5000 apgalvojumiem un 8000 vaicājumiem. Šie testi validē definēto algoritmu, ne vispārīgu izpratni vai interneta faktu patiesumu. NXM2 sākotnējais tīmekļa/lokālās dokumentācijas asociāciju grafs saglabāts, bet netiek automātiski pārveidots par loģiskiem faktiem. Mērījumi ir no testa hosta, ne Intel i3. Rust no_std integrācijai vēl vajadzīgs atmiņas lasītājs/rakstītājs un noteikumu dzinējs, diska draiveris un tīkla/satura adapteris. Loģikas noteikumi ieprogrammēti, sistēma apgūst konkrētās saites, nevis pati izgudro noteikumus.
