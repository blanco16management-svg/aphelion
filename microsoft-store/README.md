# Put Aphelion in the Microsoft Store

You need about an hour, a phone with a camera and your passport or ID card. It costs nothing. You can do all of it on a Mac.

**Open [`page.html`](page.html) first** (double-click it). It shows how Aphelion looks in the Store, and every text has a **Copy** button.

---

## 1. Make a developer account

1. Go to **[storedeveloper.microsoft.com](https://storedeveloper.microsoft.com)** and choose **Get started for free**. Start there, not in Partner Center.
2. Choose **Individual developer** and sign in with your Microsoft account.
3. Take a photo of your ID and a selfie when it asks.
4. Wait about 5 minutes. Then open **[Partner Center](https://partner.microsoft.com/dashboard)**. You should see **Apps & games**.

> An individual account can't be changed into a company account later.
> The name you choose as publisher is shown to everyone in the Store.

## 2. Reserve the name

1. **Apps & games** → **New product** → **MSIX or PWA app**.
2. Type `Aphelion Web Browser` → **Check availability** → **Reserve product name**. Done on 28 December 2026.

> The package has to carry the same name. It is written in [`package/identity.txt`](package/identity.txt).
> You then have 3 months to send the app in.

## 3. Copy three values

In your new product: **Product management** → **View app identity details**. Keep this page open. You need:

| Partner Center calls it | It looks like |
| --- | --- |
| Package/Identity/Name | `12345Name.Aphelion` |
| Package/Identity/Publisher | `CN=1A2B3C4D-…` |
| Package/Properties/PublisherDisplayName | `Your publisher name` |

## 4. Make the package

GitHub does this for you, on a Windows computer.

1. Open Aphelion on GitHub → **Actions** → **Microsoft Store package** → **Run workflow**.
2. Paste the three values, exactly as they are. The last field can stay empty. Press the green **Run workflow**.
3. Wait until it has a green check mark. That can take a while.
4. Click the run. At the bottom, download **microsoft-store-package** and unzip it.
5. The file you need ends with **`-for-the-Store.msix`**.

> Does the name end with `only-for-trying`? Then a value was missing. Run it again with all three.

## 5. Fill in the Store page

In Partner Center: your product → **Start your submission**. Go through the parts from the top. Copy the texts from [`page.html`](page.html).

| Part | What to do |
| --- | --- |
| **Pricing and availability** | All markets. Price: **Free**. Leave the rest |
| **Properties** | Category: **Utilities & tools**. Does it handle personal information: **Yes**. Paste the privacy policy, website and support links |
| **Age ratings** | It is an app, not a game. Is it a web browser, or does it open the whole internet: **Yes**. Can users talk to each other or share things with each other in the app: **No**. The chat only goes to you, and an @handle is only a name. Does it share the user's location with others: **No**. Violence, gambling, purchases and the rest: **No** |
| **Packages** | Drag in the `.msix` file. Keep only **Windows Desktop** ticked |
| **Store listings** | Run `node microsoft-store/pictures/make.mjs listing ~/Downloads/Aphelion-Store`, then **Import listings** → **Import folder** and choose that folder. It has every text and picture. Or do it by hand: choose **English**, paste the texts and drag in the pictures (below) |
| **Submission options** | Paste **Notes for certification**, and the reason for **runFullTrust** where it asks |

**The pictures** are in the folder [`pictures`](pictures):

| Where | Which files |
| --- | --- |
| Screenshots, Desktop | `1-home.png` to `6-split.png`, in that order. Give each its caption |
| 2:3 poster art | `poster.png` |
| 1:1 box art | `box.png` |
| 1:1 app tile icon | `icon.png` |
| 16:9 super hero art | `hero.png` |

## 6. Send it in

Press **Submit for certification**. That's it.

Microsoft now tests the app and sends you an email. If something is wrong, the email says which rule. Change it, and submit again.

---

## A new version later

1. Raise `version` in [`Cargo.toml`](../Cargo.toml), for example from `2.3.3` to `2.3.4`. The Store refuses a number it already has.
2. Do step 4 again.
3. In Partner Center: your product → **Update** → **Packages**. Drag in the new file and write what is new.
4. **Submit for certification**.

People get the new version from the Store by itself.

## Good to know

- The package needs no certificate. The Store signs it, so Windows shows no warning when people install it.
- The three values are not secret, but only you can use them.
- Someone who already has Aphelion from GitHub keeps tabs, bookmarks and settings when they install it from the Store. They can then remove the old one.
- You can write the three values in [`package/identity.txt`](package/identity.txt) once. Then the form in step 4 can stay empty.
- Changed a text in [`texts.md`](texts.md)? Run `node microsoft-store/pictures/make.mjs page` to get it into `page.html`.
