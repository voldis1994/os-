# NEURO-X NATIVE MEMORY V1

## Mērķis
Aizstāt iepriekšējā asociatīvā eksperimenta JSON glabāšanu ar kompaktu, pašu definētu atmiņas bloku, saglabājot neironu identitātes, kontekstus, svarus un iespēju ģenerēt pikseļu, viļņu un impulsu reprezentāciju. Nav LLM, AI API vai JSON atmiņas.

## Reproducēšana
Nepieciešams Python 3 un NumPy. Izpildīt `python nx_memory.py` no komplekta. Atsevišķa procesa pārbaude: `python nx_memory.py --read NX_MEMORY.raw`. Pirmais skripts pārraksta tikai testa failus savā mapē, nevis fizisku disku. Testu rezultāti RESULTS.txt. Training.txt ir ārējs testa ievades teksts, nevis NEURO-X zināšanu glabātuve. Izpildāmais prototips ir hosta programmā; bare-metal draiveru nav.

## Glabāšanas formāts
Visi vairāku baitu fiksētie skaitļi ir little-endian. 56 baitu galvene: 4 baitu magic NXM1; pieci uint32 lauki (paaudze, izlasīto teikumu skaits, vārdu skaits, kontekstu skaits, datu daļas garums); 32 baitu SHA-256 no pirmajiem 24 galvenes baitiem un datu daļas. Datu daļa: katram vārdam UTF-8 garums kā unsigned LEB128, tad vārda baiti; katram kontekstam unsigned LEB128 vērtība 2*word_id+direction (0=kreisais, 1=labais); katram vārdam savienojumu skaits un sakārtoti pāri (konteksta ID starpība, pozitīvs vesels svars), katrs LEB128. Vārdu ID sākas ar 0, konteksta ID ar 1. Izmantota iepriekš definēta 2048 paraugu viļņu telpa, maksimāli 1023 konteksti. Atmiņā nav saglabāti viļņu paraugi, pikseļi vai impulsu masīvi.

## Neironu darbība
Katrs izlasītais vārds ierosina jaunu mezglu, ja tā vēl nav. Katrs blakus esošais vārds un virziens veido konteksta mezglu, savienojuma svars ir sastapšanas reižu skaits. Vektora komponente ir svara kvadrātsakne, pēc tam vektors normalizēts. Viļņu ģenerēšanai lietota reālā inversā FFT ar normējumu, atpakaļceļam FFT. Vārdu aktivizācija ir rekonstruētā vektora skalārais reizinājums ar atmiņas vektoru. Pikseļa intensitāte = round(255*clip(aktivizācija,0,1)); impulss = 1, ja aktivizācija >=0.8. Tie ir vienas apgūtās struktūras atvasinājumi, nevis trīs neatkarīgi fiziski nesēji.

## Pastāvīgā atmiņa
NX_MEMORY.nxm ir 1. paaudzes kompaktais atmiņas bloks. NX_MEMORY.raw ir 8192 baitu simulēts bloku nesējs ar divām 4096 baitu vietām; pēc testa satur abas derīgās paaudzes, ieskaitot 2 jaunus teikumus. Jauna paaudze tiek rakstīta neaktīvajā vietā un izsaukts fsync. Nolasot pārbauda abu vietu kontrolsummas un izvēlas jaunāko derīgo. Pārbaudīts nepabeigts ieraksts un bojāta jaunākā paaudze. Tas nav pilns reāla SSD strāvas zuduma tests. Nav pārbaudīta kontroliera kešatmiņa, atomiskums vai vairāku rakstītāju piekļuve. Fiksētais bloku izmērs ir šī eksperimenta izvēle, nevis universāla arhitektūra.

## Ierobežojumi un pārnešana uz kodolu
Kompaktais bloks 1072 B ietver galveni un kontrolsummu, bet ne Python/NumPy kodu vai RAM struktūru overhead. Rezervēts fiziskā diska modelis 8192 B. Apgūtas blakus vārdu asociācijas, nevis pilna teksta atjaunošana vai vispārējs intelekts. Pikseļi, skaņa un elektriskie impulsi ir matemātiskas reprezentācijas, nevis fizisku ierīču signāli. Uz īsta NEURO-X kodola nepieciešami no_std atmiņas pārvaldnieks, SATA/AHCI vai NVMe draiveris atbilstoši ierīcei, bloku piešķiršana, mērogojams indekss, pārbaudīta avāriju noturība un FFT vai cita signāla apstrāde. Šie testi nav izpildīti uz Intel i3 vai bez hosta OS.
