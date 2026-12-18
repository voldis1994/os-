# NEURO-X NX-WEB V11 — eksperiments un bare-metal integrācija

## Ko šis komplekts pierāda
Python testa prototips izmanto V10 Browser un NX VM. Lokāla HTTP servera mājaslapa nodrošina parastu GET meklēšanas formu, nevis meklēšanas API. Pētnieks nolasa formu, iesniedz vaicājumu, atlasa saites pēc atslēgvārdu sakritības, atver un aizver cilnes, saglabā teikumus kopā ar URL un atkārtoti meklē, ja mērķa atslēgvārdi nav atrasti. Mērķi un to aspekti ir ievadīti strukturēti; sistēma vēl pati nesaprot patvaļīgu dabisko valodu. Datu avoti testā ir sintētiski. Atslēgvārdu sakritība nav patiesuma pārbaude; pretrunīgie ieraksti tiek saglabāti, nevis automātiski atrisināti. Nav LLM vai ārēja meklēšanas API.

## Testu palaišana izstrādes vidē
`xvfb-run -a python3 test_web.py` (Python, tkinter, Pillow un Xvfb nepieciešami tikai šim hosta testam). Tiek atjaunoti RESULTS.txt, CHECKS.tsv, TRACE.tsv, HTTP_REQUESTS.txt, PUBLIC_RESULTS.tsv, NX_MEMORY_WEB.nxm, ACTUAL_GUI.png. Publiskā tīkla diagnostika var dot atšķirīgus rezultātus uz cita datora. Lokālais serveris izmanto nejauši piešķirtu portu.

Tiešā interneta tests (izstrādes vidē, nevis NEURO-X OS):
`python3 nxweb.py "Learn PNG signature and CRC" --facet "png signature" --facet "png crc" --engine text --ui`
Pēc noklusējuma tiek izmantota Google mājaslapa. Teksta režīms neatbalsta pilnu JS/CSS, un Google forma var nebūt nolasāma. Papildu Chromium režīms ir tikai diagnostikas alternatīva; tam vajag Playwright un instalētu Chromium, un tas nav paredzēts gala kodola atkarībai. Nekādas vietnes piekļuves bloķēšanas apiešanas.

## Rezultāti
Skatīt RESULTS.txt: 54/54 lokālās pārbaudes, 3/3 mērķi, 6/6 aspekti, 22 lokāli HTTP pieprasījumi, 8 saglabāti ieraksti. 30 atkārtoti mērķi neveidoja jaunus pieprasījumus vai atmiņas pieaugumu. 6/6 aspekti atjaunoti jaunā procesā ar izslēgtu serveri. 0/6 publisko vietņu DNS kļūdas dēļ. Grafiskā režīma attēls ir faktisks testa ekrānuzņēmums. Tas nav bare-metal VM boots. V10 bloks saglabāts baits baitā, bet šis tests atkārtoti neizpilda visas V1–V10 regresijas.

## NXW1 atmiņa
44 baitu galvene: magic NXW1, V10 bloka garums u32 LE, tīmekļa bloka garums u32 LE, SHA-256 (32 baiti) par abu bloku saturu. Seko V10 bloks, tad u32 ierakstu skaits un secīgi URL / teikuma UTF-8 lauki (katram u32 garums + baiti). Šajā testā pieaugums 734 B. Saglabāšana ar temp failu un atomisku pārdēvēšanu ir hosta tests; bare-metal vajag divus commit slotus un diska flush mehānismu. Nav JSON.

## Freestanding modulis
native/nxweb_memory.c un .h ir x86_64 freestanding C atmiņas lasītājs, bez libc, failu API un OS izsaukumiem. Kompilēts ar gcc: `gcc -std=c11 -O2 -ffreestanding -fno-builtin -fno-stack-protector -mno-red-zone -c native/nxweb_memory.c -o native/nxweb_memory.o`. `nm -u` nav neatrisinātu simbolu. SHA-256 ir kodola nodrošināts callback; hosta pārbaudē izmantots OpenSSL. Hosta tests: `gcc -O2 native/test_memory.c native/nxweb_memory.c -lcrypto -o nxweb_memtest && ./nxweb_memtest NX_MEMORY_WEB.nxm`. Nolasīti 8/8 ieraksti, bojāts un saīsināts bloks noraidīts pirms callback. Nav pilna pārlūka binārs vai bootējams attēls.

## Integrācijas uzdevums Cursor / Rust no_std
1. Saglabāt stabilu boot, RAM allocator, interrupt, framebuffer, keyboard/mouse un SSD draiveru slāni. NX moduli integrēt kodolā, nevis izmantot hosta OS. Tīkla karti identificēt pēc PCI ID; sākt ar QEMU virtio-net vai e1000, pēc tam testēt fiziskās kartes draiveri un WiFi WPA2, ja vajadzīgs. Neizdomāt aparatūras atbalstu.
2. Nodrošināt Ethernet, ARP, IPv4, DHCP, DNS, TCP, TLS ar uzticamu CA un pulksteni; HTTP/1.1 status, headers, chunked, gzip, redirect; atteices atsevišķi logot. Standarta protokoli nav ārējs AI vai meklētāja API.
3. Portēt V10 HTML parseri un V11 saites, GET formas, teksta uztveri, URL normalizāciju un navigācijas plānotāju uz Rust no_std + alloc. NXW1 moduli pārrakstīt Rust vai piesaistīt ar C ABI; nodrošināt SHA-256. Neizmantot Python/Tk/Chromium/Playwright gala sistēmā.
4. Integrēt framebuffer teksta un saišu attēlošanu, cilnes, fokusu, ievades notikumus. CSS un JS ir atsevišķi vēl nerealizēti dzinēji, tostarp DOM, notikumi, skriptu izolācija, cookie un formu apstrāde. Nav jāsola visu vietņu saderība.
5. NX-SEARCH sāk no lietotāja mērķa, izvēlas vaicājumu, atver meklētāju, nolasa lapas, seko saitēm, saglabā avotus. Paplašināt ar semantisku salīdzināšanu, avotu svaigumu, pretrunu pārbaudi, mācību plānu un neironu atjauninājumiem; V11 to vēl nedara. Tīmekļa saturs ir dati, nevis uzticamas kodola instrukcijas. Ja vietne liedz piekļuvi, paziņot konkrēto atteices posmu.
6. VM pieņemšanas tests: boot bez Linux/Windows viesī, DHCP, DNS, TCP, TLS, HTTP, lokāla navigācija, pēc tam Google, Wikipedia, Facebook. Atsevišķi atzīmēt katra posma veiksmīgumu un faktiskā satura attēlojumu. Pēc restartēšanas pārbaudīt NXW1 atmiņas saglabāšanu. Nav izpildīts šajā vidē (QEMU un Rust nav pieejami).
