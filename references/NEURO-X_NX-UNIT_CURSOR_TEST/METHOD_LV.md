# NEURO-X NX-UNIT / eksperiments 01

## Mērķis
Pārbaudīt rekursīvu burtu/fragmentu saspiešanu un vienotu pikseļa, skaņas un elektriskā impulsa matemātisku reprezentāciju. Nav LLM, ārēja API vai fizisku strāvas mērījumu.

## Atkārtošana
Python 3, NumPy. Pēc ZIP atarhivēšanas:
```sh
python -m pip install numpy
python nx_unit_test.py corpus.txt
python nx_unit_test.py --decode knowledge.nxu
```
`corpus.txt` satur tieši testa ievadi, tāpēc atkārtošanai nav jāinstalē countryinfo. `--make-corpus` pēc izvēles ģenerē citu korpusu no lokāli pieejamajiem Python standarta bibliotēkas docstrings un countryinfo datiem. Laiki dažādās vidēs atšķirsies.

## 1. Jaunās valodas saspiešanas algoritms
1. Dekodē UTF-8 pa Unicode rakstzīmēm, katrai piešķir ID. ID 0 ir bloka atdalītājs, ko neieraksta datu plūsmā.
2. Sadala tekstu 4096 rakstzīmju blokos. Saskaita blakus esošo ID pārus visos blokos, izņemot robežas.
3. Biežāk sastopamo pāri aizstāj ar jaunu ID un saglabā likumu ID → (A,B). Vienādus pārklājošus pārus aizstāj nepārklājoši. Jaunie ID var apvienot jau apgūtos ID; veidojas rekursīva gramatika (BPE tipa pieeja).
4. Katrā mērījuma posmā saglabā vārdnīcu, noteikumus, bloku indeksu un bitos sapakotus ID. Pēc izvēles katram blokam piemēro zlib, tikai ja tas samazina izmēru. Saglabā mazāko no pārbaudītajām versijām.
5. Dekodētājs lasa tikai arhīva vārdnīcu un noteikumus, neizmantojot oriģinālo tekstu. Tas var atjaunot vienu bloku vai visu tekstu.

## 2. Viena NX-UNIT un kopējais vilnis
ID i ir 0..1023 (10 biti). Izvēlētajā modelī visas trīs dimensijas kodē to pašu ID: pelēktoņa pikselis i, skaņas frekvence f=floor(i/32)+1 un fāze 2π(i mod 32)/32, impulsa pozīcija i. Tas nav trīs neatkarīgu datu ietilpības samazinājums.
Katrs vilņa kadrs sastāv no divām 1024 paraugu pusēm. Definē P=0.5*i/1023, S[j]=0.2*cos(2π*(f*j/1024+(i mod 32)/32)), I[j]=0.7, ja j=i, citādi 0. Kopējais vilnis W[j]=P+S[j]+I[j], W[j+1024]=P+S[j]-I[j].
Saskaitot puses un dalot ar 2, paliek P+S; atņemot puses un dalot ar 2, paliek I. Vidējā vērtība dod pikseli; FFT dod skaņas frekvenci un fāzi; maksimuma pozīcija dod impulsu. Vienā kopējā līknē kadrus var savienot secīgi. Arhīvā nesaglabā PCM paraugus: tos ģenerē no simbolu ID pēc pieprasījuma.
Ja katra dimensija satur neatkarīgu ID, vienai vienībai nepieciešama līdz 30 bitu ietilpība, nevis 10. Modelētie signāli nav izmērīta gaisma, skaņa vai strāva.

## 3. Arhīva NXU1 formāts
Little-endian; galvene `<4sBHHII`: magic NXU1, režīms (0=UTF-8, 1=Latin-1 binārajai kontrolei), alfabēta izmērs, noteikumu skaits, UTF-8 alfabēta baitu skaits, bloku skaits. Tālāk UTF-8 alfabēts; katram noteikumam `<HH` divu agrāk izveidotu ID pāris; katram blokam `<IIB` ID skaits, datu baitu garums, zlib karodziņš. Beigās bloku dati. ID platums = bit_length(alfabēta izmērs + noteikumu skaits); biti MSB-first, bloka beigās līdz 7 nulles aizpildīšanas biti. Dekodētājs nosaka bloku atrašanās vietas no garumiem. Pētniecības formāts, ne drošs parsētājs neuzticamiem failiem.

## 4. Faktiskie rezultāti

| Noteikumi | ID skaits | Tikai bitu iepakošana (B) | Ar izvēles zlib (B) | Atjaunošana |
|---:|---:|---:|---:|---|
| 0 | 999332 | 1127010 | 745008 | 100% |
| 16 | 836711 | 944227 | 705974 | 100% |
| 32 | 760322 | 858359 | 685876 | 100% |
| 64 | 670361 | 757277 | 632984 | 100% |
| 128 | 586936 | 663684 | 586209 | 100% |
| 256 | 502513 | 632012 | 513535 | 100% |
| 384 | 453924 | 571799 | 485522 | 100% |
| 512 | 420865 | 530987 | 464634 | 100% |

Sākotnējais izmērs: 1000000 B. Mazākais NXU1: 464634 B; tajā 4809 B galvene, vārdnīca, likumi un indekss. ZLIB visam tekstam: 278436 B; neatkarīgu bloku ZLIB ar garumu tabulu: 367647 B. Vēlreiz zlib uz NXU1: 463420 B (vairs nav tiešas bloku piekļuves bez ārējās paketes atpakošanas).
Nejaušu 1 MB datu kontrole: NXU1 1124047 B ar līdz 128 pāru noteikumiem; ZLIB 1000316 B. Neprognozējamie dati netika saspiesti.
Pilnajā viļņa testā 420865 vienības, 0 dimensiju kļūdas, atjaunotā teksta SHA-256 identiska: True. Signālu ģenerēšana/atjaunošana: 11.099 s šajā vidē.
Selektīva nolasīšana: 1000 bloki, 0 kļūdas, vidēji 331.53 µs. Šis ir bloka pozīcijas, ne semantiska jautājuma indekss.
Izolācija: 2000 ieraksti (1000 vienā slotā), 126000 citu slotu pārbaudes, 0 kļūdas. Neatkarīgas dimensijas: 10000 kadri, 0 kļūdas; 2000 pārbūves, 0 citu dimensiju dekodēšanas kļūdas. Tās ir simulācijas strukturālas pārbaudes, ne pierādījums fiziskai izolācijai.

| Trokšņa σ (normalizētas vienības) | Pikseļa kļūdas | Skaņas kļūdas | Impulsa kļūdas | Vienību skaits |
|---:|---:|---:|---:|---:|
| 0 | 0 | 0 | 0 | 10000 |
| 0.0001 | 0 | 0 | 0 | 10000 |
| 0.001 | 0 | 0 | 0 | 10000 |
| 0.005 | 271 | 0 | 0 | 10000 |
| 0.02 | 5877 | 0 | 0 | 10000 |
| 0.1 | 9121 | 0 | 0 | 10000 |

## 5. Secinājumi un robežas
- Rekursīva saspiešana un precīza atjaunošana darbojas; izmēra ieguvumu rada teksta atkārtojumu kodēšana un zlib, nevis amplitūda vai fiziska viļņa saspiešana.
- Parastā ZLIB joprojām uzvar arī vienādi blokotā salīdzinājumā. Nav sasniegta ietilpība zem viena bita vienai patvaļīgai zināšanu vienībai.
- Viļņa glabāšana float32 formā prasītu 8192 B uz vienu NX-UNIT; tāpēc modelis glabā tikai parametrus un ģenerē vilni pēc vajadzības.
- Pikseļu, skaņas un impulsa kanāli ir matemātiski atdalāmi. Nav pārbaudīta to fizikālā realizācija, aparatūras enerģija, reāli trokšņi vai Intel i3 veiktspēja.
- Pāru gramatika apgūst teksta struktūru, nevis faktu nozīmi vai vispārēju intelektu.
- Nākamie testi: mainīga garuma ID kodēšana, lokāla vārdnīcas papildināšana, vienas zināšanu struktūras atjauninājums un semantiski indeksēti dati.

Korpusa SHA-256: `4ba740115c77fb300c32e8a88132850c8d77d39a6ac4040c6e2ed97140a902a0`. Visas detalizētās metrikas: `results.json`.
