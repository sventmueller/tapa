## Kisebb frissítések

A frissítések mostantól csak azt töltik le, ami megváltozott, nem a teljes lemezképet, és maga a lemezkép is nagyjából negyedével kisebb.

## Gyorsabb működés

A promptnál való gépelés már nem vár a lemezre: a kiegészítések, a parancselőzmények és a parancsszínek a háttérben készülnek el. A billentyűleütések akkor is eljutnak egy programhoz, ha az kimenettel árasztja el a terminált, a sima szöveges kimenet pedig ismét olyan gyors, mint az 1.0.10 előtt. A lapváltás kevesebb munkával jár, az ügynöklapok pedig már nem építik újra a beszélgetést egy hosszú válasz minden szavánál vagy egy futó parancs minden soránál.

## Kisebb memóriaigény

Az összes terminál egyetlen közös glifa-gyorsítótárat használ, amely a korábbi méretének negyede. Az elrejtett és a takarásban lévő ablakok visszaadják a grafikus memóriájukat, a Git-panel csak megnyitáskor épül fel, és annak a munkaterületnek az ablakai, amely 15 perce nem volt látható, felszabadulnak. Az ügynökbeszélgetések kevesebb kész nézetet tartanak meg.

## Megbízhatóbb működés

A programok többé nem tudják lefagyasztani vagy összeomlasztani a Tapát képekkel, regisztrált glifákkal vagy 3D-modellekkel: a fájlok és képek időkorláttal töltődnek be a háttérben, az animációk, glifák és modellek pedig memóriakorlátokon belül maradnak. A munkaterületek egy változás után 30 másodperccel mentődnek, nem csupán a Tapából való kilépéskor, és egy olvashatatlan mentett állapot félrekerül, ahelyett hogy felülíródna. Az ügynökök sérült beállításfájljai többé nem állnak vissza alapértékre, és egy második Tapa-példány már nem veszi át az első SSH-jelszókéréseit. Ha a Tapa egy része a háttérben meghibásodik, az érintett lap szabályosan bezárul, a hiba pedig a naplóba kerül.
