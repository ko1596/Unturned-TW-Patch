// Generates translation/Localization/Tchinese/EconInfo.json from Unturned's EconInfo.bin
// Cross-references translation/Bundles/Items and translation/Bundles/Mythics for 100% glossary consistency.
const fs = require('fs');
const path = require('path');

const GAME_DIR = process.argv[2] || 'C:\\Program Files (x86)\\Steam\\steamapps\\common\\Unturned';
const PACK_DIR = path.resolve('translation');
const OUT_FILE = path.join(PACK_DIR, 'Localization', 'Tchinese', 'EconInfo.json');

function parseDat(file) {
  const m = new Map();
  if (!fs.existsSync(file)) return m;
  const txt = fs.readFileSync(file, 'utf8').replace(/^\uFEFF/, '');
  for (const line of txt.split(/\r?\n/)) {
    const t = line.trim();
    if (!t || t.startsWith('//')) continue;
    const match = line.match(/^(\S+)(?:\s+(.*))?$/);
    if (match) m.set(match[1], (match[2] ?? '').trim());
  }
  return m;
}

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

// 1. Load item & mythic glossaries directly from our translation pack + game English.dat
const enToTwItem = new Map();
const enToTwMythic = new Map();

for (const f of walk(path.join(PACK_DIR, 'Bundles'))) {
  if (path.basename(f) !== 'Tchinese.dat') continue;
  const rel = path.relative(PACK_DIR, f).replace(/\\/g, '/');
  const engPath = path.join(GAME_DIR, path.dirname(rel), 'English.dat');
  const engDat = parseDat(engPath);
  const twDat = parseDat(f);

  if (rel.startsWith('Bundles/Mythics/')) {
    const en = engDat.get('Particle_Tag_Name');
    const tw = twDat.get('Particle_Tag_Name');
    if (en && tw) enToTwMythic.set(en, tw);
  } else {
    const en = engDat.get('Name');
    const tw = twDat.get('Name');
    if (en && tw) enToTwItem.set(en, tw);
  }
}

// Extra mythical / cosmetic effect tags not stored under Bundles/Mythics
const EXTRA_MYTHICS = {
  'Dynamic': '動態特效',
  'Uses Beard Color': '套用鬍鬚顏色',
  'Uses Hair Color': '套用髮色',
  'Uses Skin Color': '套用膚色',
  'Fire-Chained': '烈焰鎖鏈',
  'Frost-Chained': '寒霜鎖鏈',
  'Crimson Navigator': '緋紅羅盤',
  'Inkflame': '墨焰',
  'Palm Nights': '棕櫚之夜',
  'Pretty Ipê': '風鈴木花語',
  'Radar Locked': '雷達鎖定',
  'Heat Locked': '熱能鎖定',
  'Shutterbug': '快門閃光',
  'Sky Lantern': '天燈祈願',
  'Soul Shattered': '靈魂碎裂',
  'Spirit Signs': '靈符',
  'Sugar Rush': '糖果狂潮',
  'Thorny Roses': '荊棘玫瑰',
};
for (const [k, v] of Object.entries(EXTRA_MYTHICS)) {
  if (!enToTwMythic.has(k)) enToTwMythic.set(k, v);
}

// 2. Decode EconInfo.bin (matching TempSteamworksEconomy.cs BinaryReader format)
const buf = fs.readFileSync(path.join(GAME_DIR, 'EconInfo.bin'));
let pos = 0;
const readInt32 = () => { const v = buf.readInt32LE(pos); pos += 4; return v; };
const readInt64 = () => { const v = buf.readBigInt64LE(pos); pos += 8; return v; };
const readBool = () => buf[pos++] !== 0;
const read7BitInt = () => {
  let count = 0, shift = 0;
  while (true) {
    const b = buf[pos++];
    count |= (b & 0x7f) << shift;
    if ((b & 0x80) === 0) break;
    shift += 7;
  }
  return count;
};
const readString = () => {
  const len = read7BitInt();
  const s = buf.toString('utf8', pos, pos + len);
  pos += len;
  return s;
};

const version = readInt32();
const itemCount = readInt32();
const rawItems = [];
for (let i = 0; i < itemCount; i++) {
  const name = readString();
  const display_type = readString();
  const description = readString();
  readString(); // name_color
  const itemdefid = readInt32();
  readBool(); // marketable
  readInt32(); // scraps
  pos += 16; // guid
  readInt32(); // item_skin
  readInt32(); // item_effect
  readInt32(); // quality
  readInt32(); // econ_type
  if (version >= 2) readInt64();
  if (version >= 3) readBool();
  rawItems.push({ itemdefid, name, display_type, description });
}

// 3. Translation helpers
const RARITY_MAP = {
  'Common': '普通',
  'Uncommon': '罕見',
  'Rare': '稀有',
  'Epic': '史詩',
  'Legendary': '傳說',
  'Mythical': '神話',
  'Premium': '高級',
  'Gold': '黃金',
  'Achievement': '成就',
  'Promotional': '宣傳',
};

const SLOT_MAP = {
  'Hat': '帽子',
  'Shirt': '上衣',
  'Pants': '褲子',
  'Mask': '面罩',
  'Glasses': '眼鏡',
  'Backpack': '背包',
  'Vest': '背心',
  'Bundle': '組合包',
  'Box': '寶箱',
  'Key': '鑰匙',
  'Present': '禮物',
  'Tool': '工具',
  'Ragdoll Effect': '布娃娃特效',
  'Ragdoll Modifier Tool': '布娃娃特效修改工具',
  'Stat Tracker': '數據追蹤器',
  'Stat Counter Tool': '擊殺計數器工具',
  'Mystery Box': '神秘寶箱',
  'Gift Present': '禮物盒',
  'Crafting Material': '合成材料',
  'Weapon Kit': '武器套組',
  'Item': '物品',
  'Cosmetic': '造型',
  'Vehicle': '載具',
  'Emote': '表情動作',
};

function translateDisplayType(dt) {
  if (!dt) return dt;
  let rest = dt.trim();
  const prefixParts = [];

  for (const [en, tw] of Object.entries(RARITY_MAP)) {
    if (rest === en) return tw;
    if (rest.startsWith(en + ' ')) {
      prefixParts.push(tw);
      rest = rest.slice(en.length + 1);
      break;
    }
  }
  if (rest === 'Workshop') {
    prefixParts.push('工作坊');
    return prefixParts.join(' ');
  }
  if (rest.startsWith('Workshop ')) {
    prefixParts.push('工作坊');
    rest = rest.slice('Workshop '.length);
  }

  if (SLOT_MAP[rest]) {
    prefixParts.push(SLOT_MAP[rest]);
    return prefixParts.join(' ');
  }

  if (rest.endsWith(' Skin')) {
    const weaponEn = rest.slice(0, -5);
    const weaponTw = enToTwItem.get(weaponEn) || weaponEn;
    prefixParts.push(`${weaponTw} 塗裝`);
    return prefixParts.join(' ');
  }

  prefixParts.push(rest);
  return prefixParts.join(' ');
}

function translateSkinDetailLine(line) {
  const fixed = {
    'Layered Attachments': '支援分層配件貼圖',
    'Fallback Attachments': '支援配件備用貼圖',
    'Overrides Model': '替換武器 3D 模型',
    'Per-Level Dawn Luminescence': '隨地圖黎明發光效果',
    'Per-Level Dusk Luminescence': '隨地圖黃昏發光效果',
  };
  if (fixed[line]) return fixed[line];
  if (line.endsWith(' Skin')) {
    const base = line.slice(0, -5);
    if (enToTwItem.has(base)) return `${enToTwItem.get(base)} 塗裝`;
    if (base.endsWith(' Iron Sights')) {
      const w = base.slice(0, -12);
      const wTw = enToTwItem.get(w) || w;
      return `${wTw} 機械瞄具塗裝`;
    }
    if (base.endsWith(' Magazine')) {
      const w = base.slice(0, -9);
      const wTw = enToTwItem.get(w) || w;
      return `${wTw} 彈匣塗裝`;
    }
    if (base.endsWith(' Box')) {
      const w = base.slice(0, -4);
      const wTw = enToTwItem.get(w) || w;
      return `${wTw} 彈箱塗裝`;
    }
    if (base.endsWith(' Drum')) {
      const w = base.slice(0, -5);
      const wTw = enToTwItem.get(w) || w;
      return `${wTw} 彈鼓塗裝`;
    }
    if (base.endsWith(' Clip')) {
      const w = base.slice(0, -5);
      const wTw = enToTwItem.get(w) || w;
      return `${wTw} 彈夾塗裝`;
    }
    if (base.endsWith(' Scope')) {
      const w = base.slice(0, -6);
      const wTw = enToTwItem.get(w) || w;
      return `${wTw} 瞄準鏡塗裝`;
    }
    return `${base} 塗裝`;
  }
  return line;
}

const COMMON_FLAVOR = {
  'Masked and submerged into paint for a clean matte color.': '經遮蔽浸漆處理，呈現俐落乾淨的霧面色澤。',
  "For those days where you can't make up your mind.": '獻給那些拿不定主意的日子。',
  'Popular with rock climbers.': '深受攀岩愛好者喜愛。',
  'Very stylish.': '相當有型。',
  'Concentrate on the game with the sweat out of your eyes.': '擋住汗水不流進眼裡，全神貫注投入戰鬥。',
  "It used to be called laziness, but now it's part of the image.": '以前這叫懶散，現在這叫個人風格。',
  'Warm enough to keep you from getting cold in autumn weather.': '保暖度足以抵禦秋日涼意。',
  'Breathable for an active day at the beach.': '透氣舒適，適合在海灘盡情活動一整天。',
  'Durable, versatile, and ready for action.': '堅固耐用、用途多元，隨時準備上陣。',
  'Universal jacket for special forces.': '特種部隊通用戰術夾克。',
  'Tinted eye protection.': '染色護目鏡片，兼顧防護與造型。',
  'Let granny be happy, put on a hood!': '戴上連帽，別讓阿嬤擔心著涼！',
  'For those who appreciate style.': '獻給講究穿搭風格的人。',
  'Incredibly advanced technology merged with primitive weaponry.': '將尖端科技融入原始武器的跨時代之作。',
  'Wait... Where are my keys?': '等等……我的鑰匙去哪了？',
  'Spawning the turret weapons finally makes sense.': '這下生成砲塔武器總算合理多了。',
  'Vintage underwater equipment.': '復古潛水裝備。',
  'Great for hiding weaponry.': '非常適合藏匿武器。',
  'Convenient comms equipment.': '輕便實用的通訊裝備。',
  'Changes any equipped Shirt to appear one size larger. Defaults to a dark-gray T-shirt.': '讓已裝備的上衣外觀放大一號，預設為深灰色 T 恤。',
  'Changes any equipped Shirt to appear un-zipped. Defaults to a blue hoodie.': '讓已裝備的上衣呈現拉鍊敞開樣式，預設為藍色連帽衫。',
  'Magnificent statement of power.': '氣勢非凡的力量象徵。',
  'Ancient Japanese melee weapon.': '古老的日本近戰武器。',
  'Long, heavy stick. You can still play hockey with this, right?': '又長又沉的球桿，拿來打曲棍球應該還是沒問題吧？',
  'Equipped for reconnaissance in the barren landscape of Arid.': '專為荒蕪乾旱地帶偵察行動打造的裝備。',
  'Equipped by stealth agents of the Aprix bandit clan.': 'Aprix 盜匪幫派潛行特務專用裝備。',
  'Equipped by leaders of the Aprix bandit clan.': 'Aprix 盜匪幫派首領專用裝備。',
  'Equipped by members of the Aprix bandit clan.': 'Aprix 盜匪幫派成員標準裝備。',
};

function translateName(name, displayType) {
  let out = name;
  let mythicPrefix = '';
  if (out.startsWith('Mythical ')) {
    const rest = out.slice('Mythical '.length);
    const sortedEffects = [...enToTwMythic.keys()].sort((a, b) => b.length - a.length);
    let matched = false;
    for (const eff of sortedEffects) {
      if (rest.startsWith(eff + ' ')) {
        mythicPrefix = `神話「${enToTwMythic.get(eff)}」`;
        out = rest.slice(eff.length + 1);
        matched = true;
        break;
      }
    }
    if (!matched) {
      mythicPrefix = '神話 ';
      out = rest;
    }
  }

  // If this is a weapon/item skin ("... <WeaponEn> Skin"), localize the trailing weapon name in item name too
  if (displayType && displayType.endsWith(' Skin')) {
    let dtRest = displayType.slice(0, -5).trim();
    for (const en of Object.keys(RARITY_MAP)) {
      if (dtRest.startsWith(en + ' ')) {
        dtRest = dtRest.slice(en.length + 1);
        break;
      }
    }
    if (dtRest.startsWith('Workshop ')) {
      dtRest = dtRest.slice('Workshop '.length);
    }
    const weaponTw = enToTwItem.get(dtRest);
    if (weaponTw && out.endsWith(' ' + dtRest)) {
      out = out.slice(0, -dtRest.length) + weaponTw;
    } else if (weaponTw && out === dtRest) {
      out = weaponTw;
    }
  }

  return mythicPrefix + out;
}

function translateParagraph(p) {
  if (COMMON_FLAVOR[p]) return COMMON_FLAVOR[p];

  // Mythical Effects block
  const mythMatch = p.match(/^(<color=#[0-9a-fA-F]+>)Mythical Effects:\n([\s\S]+)(<\/color>)$/);
  if (mythMatch) {
    const effLines = mythMatch[2]
      .split('\n')
      .map(l => enToTwMythic.get(l.trim()) || l.trim())
      .join('\n');
    return `${mythMatch[1]}神話特效：\n${effLines}${mythMatch[3]}`;
  }

  // Cosmetic equip line
  const cosMatch = p.match(/^When equipped this applies the cosmetic (<color=#[0-9a-fA-F]+>[\s\S]+?<\/color>) to your character in-game\.$/);
  if (cosMatch) {
    return `裝備後會在遊戲中為你的角色套用造型 ${cosMatch[1]}。`;
  }

  // Weapon skin equip line
  const skinMatch = p.match(/^When equipped this applies the (<color=#[0-9a-fA-F]+>[\s\S]+?<\/color>) appearance to the (.+?) in-game\.$/);
  if (skinMatch) {
    const weaponTw = enToTwItem.get(skinMatch[2]) || skinMatch[2];
    return `裝備後會在遊戲中為「${weaponTw}」套用 ${skinMatch[1]} 外觀塗裝。`;
  }

  // Skin Details block
  if (p.startsWith('Skin Details:\n')) {
    const lines = p.split('\n').slice(1).map(l => translateSkinDetailLine(l.trim()));
    return `塗裝細節：\n${lines.join('\n')}`;
  }

  // Box / Key rules
  if (p === 'Does not require a key to open.\nWhen opened this will be consumed.') {
    return '無需鑰匙即可開啟。\n開啟後此物品將會消耗。';
  }
  const reqKey = p.match(/^Requires a (<color=#[0-9a-fA-F]+>[\s\S]+?<\/color>) to open\.\nWhen opened the key used will be consumed\.$/);
  if (reqKey) {
    return `需要 ${reqKey[1]} 才能開啟。\n開啟後所使用的鑰匙將會消耗。`;
  }

  // Achievement reward
  const ach = p.match(/^This was awarded for completing the (<color=#[0-9a-fA-F]+>[\s\S]+?<\/color>) achievement\.$/);
  if (ach) {
    return `完成 ${ach[1]} 成就所獲得的獎勵。`;
  }

  // Crate / Bundle summaries
  const holds = p.match(/^Holds a random item from the (<color=#[0-9a-fA-F]+>[\s\S]+?<\/color>)\.$/);
  if (holds) {
    return `內含來自 ${holds[1]} 的隨機一件物品。`;
  }
  const coll = p.match(/^Collection of all items from the (<color=#[0-9a-fA-F]+>[\s\S]+?<\/color>)\.$/);
  if (coll) {
    return `完整收錄 ${coll[1]} 的全部物品。`;
  }

  // Contains N items
  const contains = p.match(/^<i>Contains all of the following (\d+) items?:<\/i>\n([\s\S]+)$/);
  if (contains) {
    return `<i>內含以下全部 ${contains[1]} 項物品：</i>\n${contains[2]}`;
  }

  // Potential bonus items
  if (p.startsWith('<i>Potential bonus items:</i>\n')) {
    return '<i>可能額外獲得的獎勵物品：</i>\n' + p.slice('<i>Potential bonus items:</i>\n'.length);
  }

  // Potential Mythical effects
  if (p.startsWith('<i>Potential Mythical effects:</i>\n')) {
    const listStr = p.slice('<i>Potential Mythical effects:</i>\n'.length);
    const translated = listStr
      .split(', ')
      .map(e => enToTwMythic.get(e.trim()) || e.trim())
      .join('、');
    return `<i>可能出現的神話特效：</i>\n${translated}`;
  }

  return p;
}

const out = [];
let translatedNames = 0;
let translatedTypes = 0;
let translatedDescs = 0;
const untranslatedDisplayTypes = new Set();

for (const it of rawItems) {
  const newName = translateName(it.name, it.display_type);
  const newType = translateDisplayType(it.display_type);
  const newDesc = it.description
    .split('\n\n')
    .map(translateParagraph)
    .join('\n\n');

  if (newName !== it.name) translatedNames++;
  if (newType !== it.display_type) translatedTypes++;
  if (newDesc !== it.description) translatedDescs++;
  if (it.display_type && newType === it.display_type) untranslatedDisplayTypes.add(it.display_type);

  out.push({
    itemdefid: it.itemdefid,
    name: newName,
    display_type: newType,
    description: newDesc,
  });
}

fs.writeFileSync(OUT_FILE, JSON.stringify(out), 'utf8');
const stat = fs.statSync(OUT_FILE);
console.log(`Wrote ${OUT_FILE}`);
console.log(`Total items: ${out.length} (${(stat.size / 1024 / 1024).toFixed(2)} MB)`);
console.log(`Translated names: ${translatedNames}, display_types: ${translatedTypes}, descriptions: ${translatedDescs}`);
console.log(`Untranslated display_types (${untranslatedDisplayTypes.size}):`, [...untranslatedDisplayTypes].slice(0, 20));
console.log('\nSample translated entries:');
for (const sample of [out[0], out[1], out.find(x => x.display_type.includes('塗裝'))]) {
  console.log(JSON.stringify(sample, null, 2));
}
