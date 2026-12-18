# NEURO-X NATIVE MEMORY V2 — mērogošana

## Atkārtošana
Python 3, NumPy. `python nx_scale.py` pārlasa input/*.txt, izveido NX_MEMORY.nxm un izdrukā mērījumus. `python nx_scale.py --read NX_MEMORY.nxm` pārbauda atmiņas kontrolsummu un atjauno grafu. `python network_test.py` pārbauda HTTP tikai caur localhost. Nekādi AI API vai LLM netiek izmantoti pašā testa programmā.

## Avoti
01_web_notes.txt: asistenta veidoti 955 baitu kopsavilkumi no šiem tīmekļa avotiem, nevis pilni lejupielādēti dokumenti:
- https://science.nasa.gov/earth/facts/
- https://www.usgs.gov/water-science-school/science/condensation-and-water-cycle
- https://www.usgs.gov/water-science-school/science/precipitation-and-water-cycle
- https://docs.python.org/3/tutorial/introduction.html
- https://www.rfc-editor.org/rfc/rfc9110.txt
- https://www.gutenberg.org/cache/epub/11/pg11.txt
- https://www.gutenberg.org/cache/epub/1342/pg1342.txt
02: iepriekšējā testa CountryInfo datu izlase (var būt novecojusi); 03 un 05: lokāli instalētās Python standarta bibliotēkas docstring teksti, 05 ir 03 turpinājums; 04: lokālās man1 rokasgrāmatas roff avots; 06: lokālā Debian pakotņu metainformācija. Pilna apjoma avoti nav no jauna lejupielādēti. Tieša ārēja tīkla piekļuve testa procesā neizdevās (DNS). Pievienoti precīzie ievades faili atkārtošanai; izejas arhīvs nav bare-metal instalators.

## Atmiņa un signāls
Tekstu dala vārdos un skaitļos, izmanto Unicode casefold; katram jaunam simbolam piešķir stabilu veselu ID. Katram blakus esošajam pārim saglabā kreiso un labo virzienu un sastopamības skaitu. Dokumenta SHA-256 ļauj atpazīt precīzu atkārtojumu; parafrāzes netiek deduplicētas. Atmiņas formāts NXM2: magic, 64 bitu payload garums, SHA-256, varint skaiti, avotu SHA-256 un nosaukumi, UTF-8 vārdnīca, sakārtoti delta-kodēti malu ID un svari. Konteksta kods 2*ID+virziens. Neirona amplitūdas ir sqrt(svars), normalizētas ar L2 normu; binu indeksi ir konteksta kodi + 1. Reāls matemātisks vilnis ar IRFFT, atgūšana RFFT. Pikseļi ir amplitūdu kvantēta intensitāte, impulsi ir sliekšņa maska (0,15). Atsevišķi netiek saglabāti. Neironi ir programmatūras mezgli, nevis fiziskas mikroshēmas; elektriskie impulsi nav mērīti. Signālu atjaunošana pārbaudīta 63 izvēlētiem vārdiem, ne visam tīklam. Pilna grafa atjaunošana pārbaudīta ar precīzu bināro atkārtotu serializāciju un atsevišķu procesu. Avotu saraksts ir globāls, katram savienojumam nav saglabāta izcelsme. Netiek saglabāts oriģinālā teksta secīgums, pieturzīmes vai nozīme. ZLIB bez zudumiem nav tieši salīdzināms. Atmiņas faila izmērs nav RAM patēriņš; RSS ietver Python, NumPy, ievades un grafu kopijas. Mērījumi nav uz mērķa Intel i3. Šis ir hosta prototips, nevis diska draiveris vai Rust no_std kodols.
