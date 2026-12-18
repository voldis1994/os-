# NEURO-X SELF-EVOLUTION CORE V7

## Mērķis
V6 kandidāti bija fiksētas veidnes. V7 veido izpildāmas izteiksmes no primitīviem operatoriem, izvēlas mazākās atbilstošās formulas un saglabā tās kopā ar V6 atmiņu. Tas ir ierobežots simboliskās programmu sintēzes prototips, nevis autonoma OS vai paša pirmkoda pārrakstīšana.

## Algoritms
1. Termināļi: 8 bināras pazīmes un 0/1 loģikai; 3 veselu skaitļu mainīgie un -1, 0, 1, 2 aritmētikai.
2. Loģikas operatori NOT, AND, OR, XOR; aritmētikas +, -, *. Operatoru semantika ir ieprogrammēta, nevis apgūta.
3. Izteiksmes izmaksas ir tās postfix bytecode garums. Sāk ar termināļiem, tad kombinē mazākas izteiksmes: C = op(A,B), cost(C)=cost(A)+cost(B)+1. Vienargumenta operatoram cost(C)=cost(A)+1. Maksimālais garums šajā testā ir 5.
4. Funkcionāli identiskos kandidātus atmet. Loģikai salīdzina 256 bitu patiesuma tabulu; aritmētikai salīdzina vērtības uz 56 iepriekš izvēlētiem ievades punktiem (neizmantojot pārbaudes punktus un neizmantojot mērķa vērtības šajā deduplikācijā). Aritmētikas vienādība uz šiem punktiem nav vispārīgs ekvivalences pierādījums.
5. Loģikai atrod visus minimālā garuma kandidātus, kas atbilst V6 novērojumiem. Ja kandidāti nesakrīt, izvēlas neizmēģinātu kontekstu, kas maksimizē min(yes,no). Ne vairāk kā 8 papildu vaicājumi. 8 iepriekš rezervēti konteksti tiek izmantoti validācijai. Ja unikāls kandidāts nav atrasts vai validācija neizdodas, formulu neapstiprina. V6 salīdzinājumam saņem tos pašus apmācības novērojumus.
6. Aritmētikai 32 apmācības, 24 validācijas un 256 gala pārbaudes punkti katram uzdevumam. Punktu kopas nepārklājas. Izvēlas pirmo (minimālā izmēra) formulu, kas atbilst visiem mācību un validācijas piemēriem. Sintētisko mērķi zina tikai testa funkcija. Gala testu atbildes netiek izmantotas sintēzē.
7. Formulas tiek izpildītas tieši ar steka interpretatoru. Core.decide izmanto V7 formulu attiecīgajā kontekstā, ja tā ir apstiprināta, citādi izmanto V6 modeli. Trūkstošas vai apstrīdētas premisas netiek izmantotas; pretēji tiešie pierādījumi rada CONFLICT.

## NXE7 atmiņa
Little-endian galvene `<4sQQ32s`: magic NXE7, V6 apjoms, papildinājuma apjoms, SHA-256 no abu bloku konkatenācijas. Tālāk baits baitā neskarts V6 bloks un papildinājums. Papildinājums: uint32 ierakstu skaits, katram `<HBH` (ID, tips, bytecode garums), pēc tam bytecode. Tips 0 = loģika, 1 = aritmētika. Bytecode 0..7 mainīgie, 8..11 konstantes -1,0,1,2; 16 NOT; 17 AND; 18 OR; 19 XOR; 20 +; 21 -; 22 *. Nav JSON. SHA-256 aizsargā no nejauša bojājuma; nav autentiskuma paraksts. Atmiņa tiek rakstīta pagaidu failā un aizvietota atomiski saimnieka OS ietvaros; nav reāla SSD sektoru draivera vai garantijas pret strāvas zudumu.

V7 pieaugums 536 B = 52 B galvene + 4 B skaits + 48*5 B ierakstu metadati + 240 B bytecode. Iepriekšējais 1 376 194 B bloks saglabāts pilnīgi. Algoritma pirmkods, testa dati un RAM patēriņš šajā atmiņas izmērā nav ieskaitīti. V7 atmiņa glabā apstiprinātās formulas, bet ne pilnu jauno eksperimentu pieredzi; tā ir ārējos testa failos. Mācīšanās un pārbaudes ciklu var atkārtot ar testa skriptu.

## Atkārtošana
Python 3.10+; tikai standarta bibliotēka. Atarhivēt vienā mapē, `python test_v7.py`. Tikai ielādes/regresijas pārbaude: `python test_v7.py --reload`. Testa skripts izmanto seed 20261217 un pārraksta V7 testa rezultātu tabulas un V7 atmiņu, nemainot V6. `RESULTS.txt` ir izpildes izvade; `V7_FORMULAS.tsv`, `V7_QUERIES.tsv`, `V7_EVAL.tsv` ir faktiskais izveidoto formulu, papildu vaicājumu un pārbaudes rezultātu saraksts. V6 EVAL_GRID un TEST_FACTS/QUERIES nepieciešami regresijai. Matemātiskie signāli tiek pārbaudīti binārās atbildes reprezentācijai, bet neveic pašu matemātiku.

## Ierobežojumi
Visi uzdevumi ir kontrolēti, sintētiski; V6 mērķa atbildes atkārtoti izmanto tikai testa orākuls, ne kandidātu ģenerators. Atsevišķas formulas var atkārtoties dažādiem uzdevumiem, tāpēc 48 nozīmē programmu ierakstus, ne 48 obligāti atšķirīgas matemātiskās funkcijas. Neatrisinātie mod/abs gadījumi ir paredzēti kā kontrole; ne visas ārpus gramatikas funkcijas iespējams droši atpazīt. Nav patstāvīgi izgudrotu primitīvu, pirmkoda modificēšanas, vispārīga intelekta, fiziska strāvas signāla mērījuma, reāla interneta vai bare-metal testa. Ātrums mērīts šajā hosta Python vidē, ne Sony i3. Nākamais solis: apgūtu izteiksmju izmantošana kā jauni atkārtoti lietojami operatori un dinamiska izmaksu robežas paplašināšana, ar regresijas testiem.
