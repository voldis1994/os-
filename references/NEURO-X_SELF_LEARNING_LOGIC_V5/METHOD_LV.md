# NEURO-X SELF-LEARNING LOGIC V5

## Mērķis
Iemācīties konkrētus relāciju noteikumus no piemēriem un pretpiemēriem, bez LLM, AI API un JSON atmiņas. Šis ir Python/NumPy resursdatora prototips, nevis palaidams bare-metal OS. Iepriekšējā V4 atmiņa tiek ielādēta un tās jēdzieni, asociāciju malas un tiešie apgalvojumi saglabāti. Jaunais relāciju slānis izmanto V4 Brain kopīgo simbolu vārdnīcu, bet tam ir atsevišķs secināšanas algoritms; V4 HTTP Explorer nav automātiski pārslēgts uz V5.

## Palaišana
Python 3.10+ un NumPy (mantotā V4 moduļa atkarība). Izpakot ZIP, izpildīt `python test_v5.py`. Atsevišķa jaunā procesa pārbaude: `python test_v5.py --reload`. Sākuma atmiņas fails NX_MEMORY_V4.nxm ir iekļauts. Izmantojam deterministisku sēklu 20261217. Tīkla savienojums nav vajadzīgs. RESULTS.txt satur faktisko testa izvadi. Laiki atkarīgi no CPU un slodzes.

## Hipotēžu telpa
Katrs fakts ir (subjekta ID, relācijas ID, objekta ID, polaritāte 0/1). No pozitīviem, tieši neapstrīdētiem faktiem izveido relāciju pāru kopas G[p]. Hipotēzes:
- 0: p(x,y) -> h(x,y) vai not h(x,y)
- 1: p(y,x) -> h(x,y) vai not h(x,y)
- 2: p(x,y) AND q(x,y) -> h(x,y) vai not h(x,y)
- 3: p(x,z) AND q(z,y) -> h(x,y) vai not h(x,y), x != y

Šīs četras hipotēžu formas ir programmētas; konkrētās relācijas, galvas polaritāte un to kombinācija tiek meklēta no piemēriem. Simetrija ir 1. formas gadījums, ja p=h. Pārbauda 406 netriviālas kandidāthipotēzes ar nenulles ķermeņa rezultātu. Apmācības slieksnis vismaz 8 atbilstoši marķēti piemēri un neviens pretējs marķējums; validācijā vismaz 5 un neviens pretējs. Nezināmie marķējumi netiek uzskatīti par patiesiem. Pēc validācijas izņem konjunkcijas, kurām jau pietiek ar vienu validētu premisu. Minētie sliekšņi ir eksperimenta autora izvēle, nevis pašapgūti.

## Datu nošķiršana
Seši sintētiskie relāciju uzdevumi ar nejauši sajauktiem relāciju ID, katram 20 pozitīvi piemēri apmācībā un 12 validācijā, kā arī pretpiemēri. Trūkstošas premisas katrai no divu premisu formām testē atsevišķi. Atsevišķi maldinošas relācijas korelē ar mācību pozitīvajiem piemēriem, bet neatbilst validācijai. Mācību un validācijas marķējumi ir skolotāja ģenerēti. Testa faktu un marķējumu kopas netiek nodotas discover(). Testa jēdzienu nosaukumi ir iepriekš reģistrēti kopīgajā vārdnīcā, tādēļ tests pierāda jaunu relāciju kombināciju vispārināšanu, nevis pilnīgi jaunu simbolu apguvi secināšanas laikā. Testa marķējumi netiek saglabāti NX atmiņā; tie ir atsevišķos TSV failos atkārtojamības nolūkā. Mācību un validācijas fakti un marķējumi kopā saglabāti kā pierādījumu piemēri; šis prototips nesaglabā to sadalījumu pašā binārajā blokā (tas ir TSV).

Pirmais mēģinājums atrada 6 paredzētos un 4 papildu noteikumus; viens bija kļūdaini pārāk vispārīgs, jo nebija piemēru ar pirmās premisas trūkumu. Pievienoti šādi pretpiemēri un vispārīga lieko konjunkciju izņemšana, tad atkārtots kontrolēts tests. Līdz ar to gala tests nav akls ārējs etalons. Tālāk vajadzīga neatkarīga trešās puses datu kopa.

## Secināšana un signāli
Katrā iterācijā jaunais stāvoklis ir tiešo faktu kopa plus no iepriekšējā stāvokļa atvasinātie fakti. Apstrīdēti pozitīvie fakti neietilpst noteikumu premisu kopās. Atkārto līdz stabilam stāvoklim, maksimāli 8 iterācijas; ciklu vai limita gadījumā kļūda. Četri atbildes stāvokļi: SUPPORTED, REFUTED, CONFLICT, UNKNOWN. Neko nezināt nav tas pats, kas noliegt.

No pozitīva un negatīva pierādījuma esamības p,n in {0,1} ģenerē vienu 16 paraugu Walsh signālu W[i]=p*(-1)^(i&1)+n*(-1)^((i>>1)&1). Korelācija atjauno p,n; pikseļi (255p,255n), impulsi (p,n). Viļņi ir skaitliska rezultāta reprezentācija, nevis secināšanas fizikālais mehānisms. Elektriskie impulsi nav mērīti.

## NXR5 atmiņa
Little-endian galvene: 4 baitu magic NXR5, 8 baitu V4 loģikas bloka garums, 8 baitu V5 paplašinājuma garums, 32 baitu SHA-256 no abiem blokiem. Tālāk mantotais NXL3/NXM2 bloks ar papildināto vārdnīcu un V5 dati: varint noteikumu skaits, katram 7 varint (forma,p,q,galva,polaritāte,mācību atbalsts,validācijas atbalsts); varint faktu skaits, katram 4 varint (a,r,b,s). Faila ieraksts ir host adapteris ar fsync un atomisku aizstāšanu; neapgalvo fiziska SSD avārijas drošumu. Viena bita bojājuma tests atklāts ar SHA-256. Pārbaudīta identiska serializācija un iepriekšējo V4 32988 jēdzienu, 319600 asociāciju un 5292 apgalvojumu saglabāšana.

## Rezultātu interpretācija
Kontrolētajā pārbaudē 2046/2046, bez apgūtajiem noteikumiem 1440/2046. 600 pozitīva/negatīva secinājuma uzdevumi, 800 trūkstošas premisas, 600 apstrīdētas premisas, 6 mērķa konflikti, 40 neapgūtas relācijas. Atsevišķā izņēmumu testā ar 60 slēptiem pretējiem rezultātiem sistēma kļūdījās 60/60, jo izņēmumi nav pieejami premisās. Tas pierāda, ka piemēros korekta sakarība pati par sevi negarantē vispārēju patiesumu. Nav veikta dabiskās valodas vai publiskā interneta apguve. Nav pierādīta AGI, spontāna hipotēžu valodas izgudrošana vai fiziska impulsu apstrāde.

Nākamais solis: pašai sistēmai aktīvi izvēlēties diskriminējošus eksperimentus, prasīt papildu pierādījumus, atklāt izņēmumu nosacījumus un pārskatīt hipotēzes. Pirms bare-metal porta pārbaudīt secinājumu ciklus un saglabāt avotu identitāti katram jaunajam piemēram.
