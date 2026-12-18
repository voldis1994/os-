# NEURO-X GENESIS V8 — Adaptive Operator Core

## Mērķis
No iepriekš apgūtām V7 formulām automātiski izveidot parametrizētus operatorus, izmantot tos jaunu formulu sintēzei un pārbaudīt ieguvumu un trūkumus.

## Atkārtošana
Python 3.9+ (tikai standarta bibliotēka). Izpildi `python test_v8.py` šajā direktorijā; `python test_v8.py --reload` atsevišķi atkārto saglabātās atmiņas pārbaudi. Testa mērījumi atkarīgi no aparatūras. `RESULTS.txt` ir faktiskā pirmā testa izdruka; `REGRESSION.txt` ir iepriekšējā V7 testa atkārtotas izpildes izdruka (V7 pilnais komplekts vajadzīgs, lai atkārtotu šo regresiju). V8 ielādētais V7 bloks ir baits baitā identisks V7 oriģinālam.

## Algoritms
1. Ielādē NXE7 ar integritātes pārbaudi. No 24 aritmētiskajām programmām izvelk abstrakcijas. Mainīgos pārdēvē secībā pēc pirmā lietojuma, saglabājot atkārtotu argumentu identitāti. Identiskos normalizētos kodus apvieno; rezultātā seši operatori (64–69).
2. Izveido 36 jaunus uzdevumus: 12 mērķa funkcijas, katrai trīs argumentu permutācijas. Mērķa funkcijas eksistē tikai testa vidē. Sintēzes algoritms saņem 24 ievades punktus un meklē atbilstošu novērojumu parakstu. 48 citi punkti ir validācijai un 256 vēl citi punkti katram uzdevumam ir noslēguma pārbaudei. Visas metodes izmanto identiskus datus. Nejaušības sēkla 20261217.
3. Enumerē postfix programmas pieaugošā koda garuma secībā. Termināļi: 3 mainīgie un konstantes -1,0,1,2. V7 tipa bāzes operators +,-,*; V8 papildus seši makrooperatori. Makro var izmantot kā argumentu citam makro. Vienādus vērtību vektorus mācību punktos deduplicē; saglabā pirmo īsāko kodu. Tā nav matemātiska ekvivalences pierādīšana un var pazaudēt kandidātus ar nejauši vienādu parakstu.
4. Izvēlēto kandidātu pārbauda validācijā. Ja nav atbilstoša kandidāta vai validācija neizdodas, atgriež None (nezināms). Noslēguma testa punkti netiek izmantoti kandidātu atlasē.
5. Saglabā bināru NXE8 bloku un pārbauda atkārtotā procesā visus 9216 noslēguma rezultātus.

## NXE8 formāts
Little endian: 4 baitu magic NXE8, u32 V7 bloka izmērs, u32 paplašinājuma izmērs, SHA-256 (32 baiti) no V7+paplašinājuma. Tad nemainīts V7 bloks un paplašinājums: u16 operatoru skaits; katram u8 opcode, u8 argumentu skaits, u8 koda garums, koda baiti; u16 programmu skaits; katrai u16 ID, u8 garums, programmas baiti. 6 operatori, 27 programmas. 150 baiti programmu koda, 201 baits pēc pilnīgas izvēršanas; 327 baitu kopējais pieaugums ar operatoriem un metadatiem. SHA-256 nav autentifikācija. Prototipa parsētājs izmanto assert, nav rūpnieciski drošs pret ļaunprātīgi veidotiem datiem. Atmiņas formātam nav vajadzīgs JSON.

## Rezultāti un robežas
V7 tipa sintēze līdz 5 koda vienībām: 0/36. V8 līdz 5: 12/36. V7 līdz 7: 21/36. V8 līdz 6: 27/36. Neapgūtas 9 problēmas (abs, mod, floor division permutācijas), jo operatoru telpa ierobežota. Pēdējā V8 meklēšana lēnāka nekā V7 līdz 7 (skat. mērījumu), jo lielāka kombināciju telpa; salīdzinājums nav vienāds laika vai operāciju budžets. Mērīts tikai sintēzes kandidātu kopas izveides laiks, ne atsevišķa vaicājuma ātrums. Uzdevumi mērķtiecīgi veidoti no iepriekš apgūtām struktūrām, tāpēc nepierāda vispārīgu intelektu. Kļūdu trūkums attiecas tikai uz šiem datiem. V8 ir Python prototips ar ieprogrammētu sintēzes algoritmu, ne pašpārrakstošs OS. Neironu V7 dati saglabāti, bet V8 formulu sintēze ir simboliska, ne fiziska viļņu apstrāde. Rust kompilators šajā vidē nav pieejams; Rust no_std un fiziska Intel i3 palaišana nav pārbaudīta. Nav mainīts GitHub kodols. Integrācijā atdalīt uzticamo atmiņas/ierīču slāni no maināmajiem simboliskajiem operatoriem, nodrošināt resursu limitus un pārbaudītu bytecode interpretāciju.
