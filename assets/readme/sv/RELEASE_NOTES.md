## Mindre uppdateringar

Uppdateringar hämtar nu bara det som har ändrats i stället för hela skivavbilden, och själva skivavbilden är ungefär en fjärdedel mindre.

## Snabbare

Skrivandet vid prompten väntar inte längre på disken: kompletteringar, kommandohistoriken och kommandofärger förbereds i bakgrunden. Tangenter når ett program även medan det översvämmar terminalen med utdata, och ren textutdata är återigen lika snabb som före 1.0.10. Byte mellan flikar kräver mindre arbete, och agentflikar bygger inte längre om en konversation vid varje ord i ett långt svar eller varje rad i ett kommando som körs.

## Mindre minne

Alla terminaler delar en enda glyfcache på en fjärdedel av den tidigare storleken. Dolda och skymda fönster lämnar tillbaka sitt grafikminne, Git-panelen byggs först när den öppnas, och fönstren i en arbetsyta som inte har visats på 15 minuter frigörs. Agentkonversationer behåller färre färdiga vyer.

## Pålitligare

Program kan inte längre få Tapa att frysa eller krascha med bilder, registrerade glyfer eller 3D-modeller: filer och bilder läses in i bakgrunden med en tidsgräns, och animationer, glyfer och modeller håller sig inom minnesgränser. Arbetsytor sparas 30 sekunder efter en ändring, inte först när Tapa avslutas, och ett sparat tillstånd som inte kan läsas läggs åt sidan i stället för att skrivas över. Skadade inställningsfiler för agenter återställs inte längre, och en andra Tapa-instans tar inte längre över den förstas SSH-lösenordsfrågor. När en del av Tapa fallerar i bakgrunden avslutas den berörda fliken på ett rent sätt och felet skrivs till loggen.
