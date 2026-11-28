# ADR-0067: Fondale profondo, confine del mare e nuoto sott'acqua

- Stato: accettato
- Data: 2026-11-28
- Versione: v0.0.72.0

## Contesto

Il mare dell'isola aveva questi limiti:
- era profondo 2,5 m dappertutto;
- la griglia del terreno finiva a ±150 m, pochi metri oltre la costa, e oltre si nuotava
  all'infinito;
- davanti alle scogliere un muro invisibile chiudeva il mare;
- la superficie si vedeva solo da sopra;
- immergersi era possibile solo con il talento del Nuoto.

L'autore ha chiesto:
- un fondale che scenda man mano che ci si allontana, in modo naturale, fino a circa 30 m;
- almeno 100 m di mare libero davanti a ogni spiaggia;
- il confine vero lontano al largo, non a metà;
- il nuoto sott'acqua.

Ha segnalato anche altri difetti:
- a galla il personaggio stava in piedi con le spalle fuori;
- un piede usciva dall'acqua e tremava;
- in acqua si poteva colpire.

## Decisioni

- **Fondale** (`src/seabed.rs`), in funzione della distanza dalla costa:
  - piatto sotto la riva come prima (−3,5 m);
  - un pendio dolce nei primi 30 m;
  - poi giù fino a −31 m a 200 m;
  - dune di 25 m e gradoni di roccia, entro ±2,6 m dal pendio.

  La griglia del terreno lo usa nel mare. Fuori dalla griglia, un anello a maglie di 5 m fino a
  ±400 m ha mesh e heightfield propri. Dentro la griglia le quote dell'anello stanno a −60 m, sotto
  il terreno vero. `TerrainField::height_at` fuori dalla griglia restituisce il fondale.
- **Confine:**
  - sull'isola niente più barriera di riva né recinto delle scogliere;
  - un muro invisibile (heightfield a +12 m) solo oltre 200 m dalla costa;
  - la rete di sicurezza sotto il mondo passa da −30 a −45 m.

  Il continente non cambia.
- **Superficie** del mare a due facce: si vede anche da sotto.
- **A galla:**
  - fermi, il centro del corpo sta 0,6 m sotto il pelo, con l'acqua sopra le spalle e sotto il
    mento;
  - nuotando sta a 0,35 m, disteso (77°);
  - ci si avvicina alla quota senza oscillare;
  - pose «a galla» e «bracciata» di `pose.rs`.
- **Sott'acqua per tutti:**
  - C o Ctrl per scendere e Spazio per salire; in avanti si va dove guarda la camera; senza tasti si
    risale piano;
  - il corpo punta dove va;
  - fiato di base 15 s, più 4 s per rango del Nuoto e 10 s con l'Apnea dei Pescatori di Perle, che
    dà anche +15% di velocità sott'acqua;
  - la cassa sommersa resta dov'era.
- **In acqua:** niente colpi, frecce, incantesimi, scatto né posizioni; le armi vanno sulla schiena.
- **Effetti sott'acqua:**
  - nebbia verde-azzurra di circa 20 m, che scurisce con la profondità e di notte;
  - suoni d'ambiente, meteo e musica a 0,3 con una dissolvenza (`diving::muffle`).

## Conseguenze

- L'anello aggiunge circa 26.000 vertici sotto il mare. Si vede solo vicino, perché il mare è opaco
  da 14 m.
- Lo stato del pilota automatico ha i campi nuovi `/giocatore/nuota` e `/giocatore/profondita`.
