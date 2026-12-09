<p align="center">
  <img src="frontend/public/favicon.ico" alt="KV-TikTok Logo" width="100" height="100" style="border-radius: 20px; box-shadow: 0 10px 30px rgba(236,72,153,0.3);">
</p>

<h1 align="center">KV-TikTok</h1>

<p align="center">
  <strong>The self-hosted, ad-free, privacy-first TikTok web client & downloader.</strong><br>
  Browse For You feeds, search creators, and archive videos without algorithmic tracking or third-party bloat.<br>
  <i>Powered by a Python FastAPI + Playwright headless engine and a mobile-responsive React frontend.</i>
</p>

<p align="center">
  <a href="https://github.com/vndangkhoa/kv-tiktok/stargazers"><img src="https://img.shields.io/github/stars/vndangkhoa/kv-tiktok?style=for-the-badge&logo=apachespark&color=f59e0b" alt="GitHub Stars"></a>
  <a href="https://hub.docker.com/r/vndangkhoa/kv-tiktok"><img src="https://img.shields.io/docker/pulls/vndangkhoa/kv-tiktok?style=for-the-badge&logo=docker&logoColor=white&label=Pulls&color=2563eb" alt="Docker Hub Pulls"></a>
  <a href="https://fastapi.tiangolo.com/"><img src="https://img.shields.io/badge/Backend-FastAPI-009688?style=for-the-badge&logo=fastapi&logoColor=white" alt="FastAPI"></a>
  <a href="https://react.dev/"><img src="https://img.shields.io/badge/Frontend-React-61DAFB?style=for-the-badge&logo=react&logoColor=black" alt="React"></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-MIT-gray?style=for-the-badge" alt="License MIT"></a>
</p>

<p align="center">
  <a href="#-quick-start-30-seconds"><b>Quick Start</b></a> •
  <a href="#-why-kv-tiktok"><b>Why KV-TikTok?</b></a> •
  <a href="#-competitive-comparison"><b>Comparison</b></a> •
  <a href="#-killer-features"><b>Features</b></a> •
  <a href="#-first-time-cookie-setup"><b>Cookie Setup</b></a> •
  <a href="#-synology-nas-deployment"><b>Synology NAS</b></a> •
  <a href="#-star-history"><b>Star History</b></a>
</p>

---

## ⚡ Why KV-TikTok?

The official TikTok app and website are bogged down by aggressive ad injections, cross-site telemetry trackers, and forced account engagement walls. Public proxy alternatives (like ProxiTok) are often throttled or blocked by TikTok rate limits.

**KV-TikTok** gives you a private, self-hosted streaming portal running on your own home server or NAS:

- 🚫 **100% Ad-Free Experience**: Stream trending videos, search tags, and watch creator uploads with zero sponsor breaks or popups.
- 🔒 **Privacy-Preserving Proxy**: All requests to TikTok CDN are proxied through your server or fetched via headless Playwright sessions. Your personal browser and phone IP are never exposed.
- 💾 **1-Click Clean MP4 Downloads**: Download original-quality, letterboxed videos directly to your device with zero watermarks or re-compression.
- 📱 **Mobile & PWA Ready**: Designed with vertical snap-scrolling, touch gestures, and tap-to-unmute audio controls optimized for smartphones and tablets.
- 🐳 **One-Container Deployment**: Built for lightweight deployment on Synology NAS (x86_64), Unraid, and low-cost Linux VPS instances.

---

## 📊 Competitive Comparison

| Feature | 🚀 **KV-TikTok** | 📱 Official Web / App | 🌐 ProxiTok |
| :--- | :---: | :---: | :---: |
| **Self-Hostable on Home Server** | **✅ Yes (Docker / Synology)** | ❌ Cloud only | ⚠️ Complex setup |
| **Advertisements & Trackers** | **❌ 100% Blocked** | ⚠️ Heavy Ads & Telemetry | ❌ Ad-free |
| **1-Click Clean Video Download** | **✅ Yes (Direct MP4)** | ❌ Watermarked / App-gated | ⚠️ Often throttled |
| **Creator Search & Profiles** | **✅ Full Search & Feeds** | ✅ Yes | ⚠️ Frequently rate-limited |
| **Video Playback Quality** | **Full Resolution Letterbox** | Standard | Standard |
| **Accountless Browsing** | **✅ Yes (Uses server cookie vault)** | ❌ Forced login prompts | ✅ Yes |

---

## 📸 Interface Preview

```
┌─────────────────────────────────────────────────────────────────────────┐
│ [≡] 🔍 Search creators, tags, sounds...            [⚙️ Admin] [🌙 Mode] │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│                 ┌───────────────────────────────────┐                   │
│                 │                                   │                   │
│                 │        🎥 VERTICAL VIDEO          │                   │
│                 │        (Autoplay / Sound)         │                   │
│                 │                                   │                   │
│                 │   @creative_chef                  │   [❤️ 42.5K]      │
│                 │   How to make the ultimate        │   [💬 1,280]      │
│                 │   crispy smashed potatoes 🥔✨    │   [💾 Download]   │
│                 │   🎵 Original sound - Chef        │   [🔗 Share]      │
│                 │                                   │                   │
│                 └───────────────────────────────────┘                   │
│                                                                         │
│                    [ ▲ Previous ]     [ ▼ Next ]                        │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 🎯 Killer Features

### 1. 📺 Pure "For You" Feed & User Following
Enjoy infinite scrolling through viral content or track specific creator channels without having to install the TikTok app on your mobile device.

### 2. 🔇 Smart Autoplay with Tap-to-Unmute
Videos begin playing muted by default to comply with browser autoplay policies. Tap anywhere on the canvas or press <kbd>M</kbd> to toggle unmute and adjust volume dynamically.

### 3. 🛡️ Headless Session Rotation
KV-TikTok utilizes an embedded Playwright engine behind the scenes to fetch video feeds and resolve transient bot-challenges transparently.

### 4. 🗄️ Integrated Admin Cookie Dashboard
Update session cookies directly via the built-in `/admin` web interface without having to SSH into your server or edit raw configuration files.

---

## 🚀 Quick Start (30 Seconds)

### Option A: Run Prebuilt Container (Recommended)

Run KV-TikTok immediately on port `8002`:

```bash
docker run -d \
  --name kv-tiktok \
  -p 8002:8002 \
  -v ./data/cookies.json:/app/cookies.json \
  -v ./data/cache:/app/cache \
  -e ADMIN_PASSWORD=change_this_password \
  --restart unless-stopped \
  vndangkhoa/kv-tiktok:latest
```

Open **`http://localhost:8002`** in your browser to start browsing.

---

### Option B: Docker Compose

Save as `docker-compose.yml`:

```yaml
services:
  kv-tiktok:
    image: vndangkhoa/kv-tiktok:latest
    container_name: kv-tiktok
    restart: unless-stopped
    ports:
      - "8002:8002"
    environment:
      - PYTHONUNBUFFERED=1
      - ADMIN_PASSWORD=supersecretadminpassword
    volumes:
      - ./cookies.json:/app/cookies.json
      - ./cache:/app/cache
```

Start the stack:
```bash
docker compose up -d
```

---

## 🍪 First-Time Cookie Setup

TikTok enforces session tokens to view creator feeds:

1. Install the [Cookie-Editor](https://chrome.google.com/webstore/detail/cookie-editor/hlkenndednhfkekhgcdicdfddnkalmdm) extension in your desktop browser.
2. Log into [tiktok.com](https://www.tiktok.com) and click **Export ➔ Export as JSON**.
3. Visit **`http://your-server-ip:8002/admin`** on your KV-TikTok instance.
4. Log in with your `ADMIN_PASSWORD` and paste your JSON cookies.
5. The feed will immediately initialize and start streaming!

---

## 🖥️ Synology NAS Deployment

1. Open **Container Manager** (DSM 7.2+) on your Synology NAS.
2. Under **Registry**, search for `vndangkhoa/kv-tiktok` and download `latest`.
3. Create a container mapping:
   - Port: `8002:8002`
   - Volume: `/volume1/docker/kv-tiktok/cache` ➔ `/app/cache`
   - Volume: `/volume1/docker/kv-tiktok/cookies.json` ➔ `/app/cookies.json`
4. Set environment variable `ADMIN_PASSWORD`.
5. Access your client at `http://<NAS_IP>:8002`.

---

## ⚙️ Configuration & Environment

| Variable | Default | Description |
| :--- | :--- | :--- |
| `ADMIN_PASSWORD` | `admin123` | Password for the `/admin` cookie management portal |
| `PYTHONUNBUFFERED` | `1` | Enables instantaneous stdout logging for Docker |

---

## 🌟 Support & Community

If you find KV-TikTok useful for private media consumption, please support the project:

- Give the repository a **Star ⭐** on GitHub!
- Share your experience on [Reddit r/selfhosted](https://reddit.com/r/selfhosted)
- File issues or submit pull requests via [GitHub Issues](https://github.com/vndangkhoa/kv-tiktok/issues)

<p align="center">
  <a href="https://star-history.com/#vndangkhoa/kv-tiktok&Date">
    <img src="https://api.star-history.com/svg?repos=vndangkhoa/kv-tiktok&type=Date" alt="KV-TikTok Star History" width="75%">
  </a>
</p>

---

## 📄 License

Distributed under the **MIT License**. See [`LICENSE`](LICENSE) for complete details.

Developed with ❤️ by **Khoa Vo ([@vndangkhoa](https://github.com/vndangkhoa))**.
