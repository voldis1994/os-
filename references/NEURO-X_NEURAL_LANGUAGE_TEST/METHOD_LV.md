# NEURO-X — asociatīvā neironu valoda, eksperiments 01

## Mērķis
No vienkāršiem teikumiem izveidot augošu asociatīvu tīklu, kas izmanto matemātisku vilni atmiņas aktivizācijai. Tas ir digitāls prototips, nevis īsta elektriskā vai bioloģiskā neironu sistēma. Nav LLM, iepriekš apmācītu vektoru vai mākoņpakalpojuma.

## Atkārtošana
Nepieciešams Python 3 un NumPy. Izpildīt `python test.py`. Skripts pats saglabā training.txt, memory.json, example_signals.npz, results.json. Pārbaudes piemēri un mācību teksts ir skriptā. Datu kopa ir apzināti vienkārša, autora veidota; rezultāti nav vispārināmi uz nezināmu dabisku tekstu.

## Algoritms
1. Teksts sadalīts vārdos, pārveidojot tos mazajos burtos un ignorējot pieturzīmes. Katrs jauns vārds iegūst savu mezglu. Katram redzētajam kreisās/labās puses kaimiņam rodas konteksta mezgls ar stabilu frekvences indeksu. Savienojumu svars ir novērojumu skaits c(w,k). Nekādi sinonīmu pāri netiek nodoti mācīšanās funkcijai; mācību teksta autors tomēr mērķtiecīgi izmantojis līdzīgus kontekstus.
2. Normalizēts vektors v(w,k) = sqrt(c(w,k)) / sqrt(sum_k c(w,k)). Tādējādi līdzīgi konteksti veido līdzīgu iekšējo stāvokli.
3. Vilnis W[n] = sqrt(2) * sum_k v(w,k) cos(2*pi*k*n/N), N=2048, k=1..1023. Implementēts ar NumPy IRFFT. Atmiņā glabā tikai mezglu vārdnīcu un retus savienojumu skaitus, nevis katra vārda 2048 paraugus. Viļņus ģenerē pēc vajadzības.
4. FFT atjauno vektoru. Vārda aktivizācijas vērtība ir atjaunotā vektora skalārais reizinājums ar katra atmiņas vārda normalizēto vektoru. Šis prototips pārmeklē visus vārdu mezglus, nevis izmanto ātru selektīvu indeksu. Pikseļa intensitāte ir round(255*clip(score,0,1)), impulss = score >= 0.8. Šīs ir viena stāvokļa atvasinātas reprezentācijas, nevis trīs neatkarīgi informācijas nesēji. Teikuma vektors ir normalizēta pazīstamo vārdu vektoru summa.
5. Jaunus vārdus un kontekstus pievieno, esošo indeksu nemainot. Fiksēta 1023 kontekstu ietilpība ir prototipa ierobežojums.

## Testi un interpretācija
- 46 mācību teikumi; 6 vārdu un 6 pilnīgi jaunu teikumu salīdzinājumi. Pārbaudīts, vai paredzētais līdzīgais variants saņem lielāku līdzības vērtējumu nekā viens konkrēts negatīvais variants. Tas nav vispārējs sinonīmu atpazīšanas tests. Daži pāri ir saistīti jēdzieni, nevis universāli sinonīmi.
- 1000 signālu ģenerēšanas/atjaunošanas testi; pieci trokšņa līmeņi, katrā 1000 divu kandidātu salīdzinājumu. Troksnis ir neatkarīgs Gausa troksnis katrā paraugā, sigma izteikta tīrā viļņa RMS vienībās. Liels paraugu skaits un ortogonālās frekvences palīdz trokšņu slāpēšanā; tas nav aparatūras mērījums.
- Atmiņas atjaunošana no JSON, papildu divu teikumu mācīšana un visu agrāko vektoru pārbaude (papildu teikumiem nav kopīgu vārdu ar sākotnējiem).
- Negatīvās kontroles: nezināms vārds, noliegums, vārdu secība, pretēju jēdzienu vienāds konteksts. Modelis nespēj atšķirt noliegumu, vārdu secību un pretējas nozīmes vienādos kontekstos. Nav faktu loģikas, gramatikas, autonomas spriešanas vai dabiskas valodas izpratnes pierādījuma.
- JSON atmiņa nav saspiešanas formāts un šajā mazajā testā aizņem vairāk nekā mācību teksts. Neironu arhitektūras noteikumi, frekvenču piešķiršana, aktivizācijas slieksnis un mācību dati ir autora izvēlēti; sistēma iemācās savienojumu svarus, nevis izgudro savu algoritmu.
