import type { ItemSummary } from "./types";

/** Known names, matched against each part of the address, so "amazon" covers amazon.com and amazon.co.uk. */
const KNOWN: Record<string, string> = {
  Shopping: "amazon ebay etsy aliexpress alibaba temu shein walmart target bestbuy costco ikea noon jarir extra namshi haraj salla zid ounass sephora nike adidas zara hm asos zalando trendyol hepsiburada newegg wayfair homedepot lowes macys nordstrom uniqlo shopify gumroad iherb banggood wish mercari poshmark depop vinted farfetch",
  Money: "paypal stripe wise revolut payoneer westernunion chase wellsfargo bankofamerica citi citibank capitalone americanexpress amex hsbc barclays visa mastercard discover venmo cashapp klarna affirm tabby tamara stcpay stcbank urpay alrajhibank alinma alahli snb riyadbank bankalbilad anb sab emiratesnbd adcb binance coinbase kraken bybit okx robinhood etrade fidelity schwab vanguard tradingview quickbooks intuit mint ynab lemonsqueezy paddle",
  Tech: "github gitlab bitbucket google microsoft live microsoftonline apple icloud openai chatgpt anthropic claude x-ai perplexity huggingface cursor replit vercel netlify cloudflare supabase firebase aws digitalocean heroku render railway linode hetzner vultr namecheap godaddy hostinger docker npmjs pypi stackoverflow jetbrains atlassian sentry datadog mongodb neon planetscale resend sendgrid twilio postman figma canva adobe framer webflow wordpress wix squarespace unity unity3d unrealengine nvidia intel samsung oracle ibm dropbox box mega lastpass bitwarden 1password nordvpn expressvpn protonvpn elevenlabs midjourney runwayml higgsfield expo ngrok algolia auth0 clerk mozilla",
  Social: "facebook instagram twitter x tiktok snapchat reddit discord telegram whatsapp pinterest tumblr threads linkedin mastodon bsky quora medium vk messenger signal wechat line viber skype clubhouse tinder bumble",
  Entertainment: "netflix youtube spotify disneyplus hulu hbomax max primevideo twitch crunchyroll shahid mbc osn starzplay anghami soundcloud deezer tidal audible vimeo imdb letterboxd patreon kick dailymotion bilibili plex",
  Games: "steampowered steamcommunity epicgames playstation sonyentertainmentnetwork xbox nintendo roblox minecraft mojang ea origin ubisoft ubi blizzard battle riotgames leagueoflegends valorant rockstargames gog itch supercell garena pubg activision callofduty faceit chess pokemon hoyoverse mihoyo g2a razer",
  Travel: "booking airbnb expedia agoda trivago tripadvisor skyscanner kayak hotels marriott hilton hyatt accor uber lyft careem bolt grab emirates qatarairways saudia flynas flyadeal etihad flydubai turkishairlines britishairways lufthansa delta united aa ryanair easyjet almosafer wego rehlat klook getyourguide trainline sixt hertz",
  Food: "ubereats doordash grubhub deliveroo talabat jahez hungerstation keeta mrsool toyou starbucks mcdonalds kfc dominos pizzahut burgerking instacart zomato swiggy opentable hellofresh justeat",
  Work: "slack zoom notion trello asana monday clickup airtable salesforce hubspot zendesk intercom freshdesk miro loom calendly docusign basecamp linear webex workday bamboohr gusto deel upwork fiverr freelancer toptal indeed glassdoor bayt mailchimp zoho odoo xero wave evernote grammarly",
  Learning: "coursera udemy edx khanacademy duolingo skillshare udacity codecademy pluralsight brilliant quizlet blackboard instructure moodle classroom scribd academia researchgate datacamp leetcode hackerrank noor madrasati rwaq edraak chegg",
  Health: "myfitnesspal strava fitbit garmin whoop headspace calm zocdoc teladoc sehhaty webmd healthline peloton flo nahdi nahdionline aldawaa vezeeta",
  Government: "absher nafath tawakkalna balady qiwa mudad muqeem najiz etimad zatca gosi irs usps royalmail",
  Email: "gmail outlook hotmail yahoo proton protonmail fastmail zohomail tutanota gmx aol yandex",
};
/** For addresses that aren't known. The first match wins. */
const HINTS: [RegExp, string][] = [
  [/(^|\.)(gov|gob|gouv|mil)(\.|$)/, "Government"],
  [/(^|\.)(edu|ac)(\.|$)|school|academy|university|course|learn/, "Learning"],
  [/bank|\bpay|pay\b|wallet|finance|invest|crypto|insurance|credit/, "Money"],
  [/shop|store|market|fashion|(^|\.)buy/, "Shopping"],
  [/game|gaming|play\b/, "Games"],
  [/hotel|travel|flight|airline|airways|\bair\b|tickets?\b/, "Travel"],
  [/food|pizza|burger|coffee|restaurant|recipe|kitchen/, "Food"],
  [/clinic|health|pharma|doctor|medical|fitness|\bgym/, "Health"],
  [/(^|\.)(web)?mail\b/, "Email"],
  [/movie|music|video|stream|\btv\b|anime|cinema/, "Entertainment"],
  [/\.(dev|io|ai|app|tech|cloud|sh|codes?)$|cloud|host|vpn|software|labs?\b/, "Tech"],
];
export const OTHER = "Other";

const byName = new Map(Object.entries(KNOWN).flatMap(([group, names]) => names.split(" ").map((name) => [name, group] as const)));

/** The groups Strongbox sorts into by itself. */
export const BUILT_IN = [...Object.keys(KNOWN), OTHER];

/** The group the person chose, or else one by address, worked out on this PC. */
export const groupOf = (item: Pick<ItemSummary, "url" | "group" | "title">) => item.group || automatic(item);

export function automatic(item: Pick<ItemSummary, "url" | "title">): string {
  let host = "";
  try { host = new URL(/^[a-z][a-z0-9+.-]*:/i.test(item.url) ? item.url : `https://${item.url || item.title.trim().replace(/\s+/g, "-")}`).hostname; } catch { return OTHER; }
  const parts = host.toLowerCase().split(".");
  // Leave out the ending, so the "ai" in "some.ai" is not read as a name. Subdomains count last: mail.google.com is Email.
  if (/^(mail|webmail)$/.test(parts[0])) return "Email";
  const names = parts.length > 1 ? parts.slice(0, -1).reverse() : parts;
  for (const name of names) {
    const group = byName.get(name);
    if (group) return group;
  }
  return HINTS.find(([pattern]) => pattern.test(host))?.[1] ?? OTHER;
}

/** Groups that have something in them, in order of name, with Other last. */
export function grouped(items: ItemSummary[]): [string, ItemSummary[]][] {
  const groups = new Map<string, ItemSummary[]>();
  for (const item of items) groups.set(groupOf(item), [...(groups.get(groupOf(item)) ?? []), item]);
  for (const list of groups.values()) list.sort((a, b) => a.title.localeCompare(b.title));
  return [...groups].sort(([a], [b]) => Number(a === OTHER) - Number(b === OTHER) || a.localeCompare(b));
}
