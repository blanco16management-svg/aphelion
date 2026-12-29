// Which names are too rude or hateful to stand on a public page. Chosen by hand, with help from the lists at
// github.com/LDNOOBW/List-of-Dirty-Naughty-Obscene-and-Otherwise-Bad-Words (CC BY 4.0). A list never finds everything, so every page also has "Report".

/// Not allowed anywhere in a name.
const ANY = `fuck fuk phuck motherf cunt nigger nigga niggr faggot kike wetback beaner towelhead raghead sandnig tranny shemale retard
bitch whore slut pussy blowjob handjob rimjob cumshot gangbang bukkake jizz dildo penis vagina porn hentai masturbat ejaculat asshole arsehole cocksuck bullshit dickhead shithead shitface eatshit wanker
rapist raping molest pedophil paedophil pedofil childsex kidsex jailbait incest bestiality zoophil
hitler himmler goebbels nazi siegheil heilh whitepower whitepride kukluxklan gasthe killall killyour killjews killmuslim killblack jewhat gaybash deathto lynch genocide holocaust massshoot schoolshoot suicidebomb
knulla fitta horunge blattejavel negerjavel svartskalle hurensohn arschloch schwuchtel kanake hijodeputa hijoputa maricon gilipollas filsdepute encule niquetamere niqueta putain connard puttana vaffanculo cazzo frocio caralho filhodaputa kurwa pizda blyat vittu huora klootzak kankerh hoerenz`.split(/\s+/);
/// Words that only look bad because of what is inside them.
const FINE = /scunthorpe|therapist|draping|graping|scraping|ashkenazi|nazi(?=r|m|a|f|y|l|n|sh)|snigger|swank|pussycat|beanery|kikeri|agapornis|openis(?=s|n|t|l)|penistone|retardant|cazzola/g;
/// Not allowed as a whole name, or between two _ .
const ALONE = new Set(`anal anus arse ass asses balls bastard blyad boner boob boobs butt chink cialis clit cock cocks coon coons cp cum cumming dick dicks fag fags feces felch fgt gook gspot gyp hoe hoes horny jap japs jihadi kkk kys lolita milf muff nude nudes negro nonce orgasm orgy paki pakis pedo pedos piss poof poon prick pthc queef rape raped rapes scat scrotum semen sex sexy shit shits shitty smegma smut spastic spic spics tard tit tits titties titty turd twat viagra vulva wank wog xxx yid zog
1488 88hh hh88 rahowa
bajs bog bogar bogjavel fan hora horor kuk kukar kuksugare neger negrer blatte blattar pattar rov runka runkar sieg
arsch fick ficken fotze hure muschi neger nutte scheisse schlampe wichser zigeuner judensau
cono coño culo joder mierda pendejo polla puta puto verga zorra
bite chatte con conne merde negre nichon pd pede pute salope
cagna coglione culo figa merda minchia negro stronzo troia buceta puta porra viado kut hoer lul neuken flikker kuk fitte pikk faen pik kusse suka luder paska pillu`.split(/\s+/).filter(w => !['fan', 'con', 'bog'].includes(w)));

const LEET = { 0: 'o', 1: 'i', 3: 'e', 4: 'a', 5: 's', 6: 'g', 7: 't', 8: 'b', 9: 'g' };
/// The same name the way a person reads it: 5h1t is a word, fuuuck is one too, and f_u_c_k as well.
export function rude(name) {
  if (/^\d+$/.test(name)) return ALONE.has(name);
  const read = s => s.replace(/\d/g, d => LEET[d] ?? d), long = s => [s.replace(/(.)\1{2,}/g, '$1'), s.replace(/(.)\1{2,}/g, '$1$1')];
  const whole = name.replace(/_/g, ''), all = new Set([whole, read(whole), read(whole).replace(/i/g, 'l'), whole.replace(/1/g, 'l').replace(/\d/g, d => LEET[d] ?? d)].flatMap(long));
  for (const s of all) { const t = s.replace(FINE, '.'); if (ANY.some(w => t.includes(w))) return true }
  // Alone, and also with numbers around it.
  const parts = [whole, ...name.split('_')].filter(Boolean);
  return parts.some(p => [p, read(p), p.replace(/^\d+|\d+$/g, ''), read(p.replace(/\d+$/, ''))].flatMap(long).some(w => ALONE.has(w)));
}
