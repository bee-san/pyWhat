# Where regexes come from

Most of pyWhat's regexes are written from the documentation of the format they identify. When a
regex is adapted from another project, it is listed here, and [NOTICE](../NOTICE) has the
project's copyright line and licence. Only projects under MIT, BSD, Apache-2.0, CC0, CC BY or a
public-domain dedication can be sources, as the regexes ship in the Python package and the Rust
crate (docs/adding-regexes.md). The rows below whose licence is "not stated" were added before
this rule; [#302](https://github.com/bee-san/pyWhat/issues/302) lists them, and nothing new may
come from them.

| Regexes | Project | URL | Licence |
|---|---|---|---|
| bug bounty regexes and their `Exploit` texts (#146; README, "Thanks") | Dora | https://github.com/sdushantha/dora | MIT. Dora's README says many of its regexes come from secretx (GPL-3.0) and ten other projects, and most of its exploitation methods from keyhacks ([#302](https://github.com/bee-san/pyWhat/issues/302)) |
| `Exploit` texts (#162) | keyhacks | https://github.com/streaak/keyhacks | not stated ([#302](https://github.com/bee-san/pyWhat/issues/302)) |
| patterns of gf (#273; README, "Thanks") | gf (tomnomnom) | https://github.com/tomnomnom/gf | MIT |
| IPv4 CIDR Block, Log4Shell (Log4j JNDI Lookup) Payload, Tox ID (#273) | patterns proposed in gf pull requests #25 (nikitastupin), #61 (jreisinger) and #84 (johndoe-sh) | https://github.com/tomnomnom/gf/pulls | MIT (gf's licence) |
| the top-level domains in Uniform Resource Locator (URL) | IANA's list of top-level domains, fetched by `cargo xtask tlds` (`scripts/get_tlds.py` before #291) | https://data.iana.org/TLD/tlds-alpha-by-domain.txt | not stated ([#302](https://github.com/bee-san/pyWhat/issues/302)) |
| Browser User Agent, Regex101 Permalink, ISO 8601 Timestamp, United Kingdom (UK) Postcode, Cron Schedule (#276) | the regex101 community library, https://regex101.com/library | [Parsing browser User Agents](https://regex101.com/r/aL8lD7/2) by OnlineCop, [regex101.com permalink id grabber](https://regex101.com/r/wY0rM7/3) by chris mccoy, [RFC3339 DateTime](https://regex101.com/r/qH0sU7/1), [UK Postcode Checker](https://regex101.com/r/tH9mQ1/1) by MaffooBristol, [Cron schedule](https://regex101.com/r/vY5eL1/1) (no author is given for the other two) | not stated by regex101 ([#302](https://github.com/bee-san/pyWhat/issues/302)) |

Regexes of the area files, one section per area so that pull requests for different areas
change different lines:

## crypto

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|
| Polkadot (DOT) Wallet Address, Kusama (KSM) Wallet Address | Polkadot SDK documentation (SS58 format); `SS58PRE` from polkadot-sdk `substrate/primitives/core/src/crypto.rs` | https://developers.polkadot.com/reference/parachains/accounts/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Stellar (XLM) Wallet Address, Stellar Secret Seed | SEP-23 (strkey) | https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0023.md | fetched 2026-12-21 | own regex, written from the format's documentation |
| Algorand (ALGO) Wallet Address | Algorand developer portal | https://dev.algorand.co/concepts/accounts/keys-signing | fetched 2026-12-21 | own regex, written from the format's documentation |
| Tezos (XTZ) Address | Tezos documentation; the prefixes from Octez `src/lib_crypto/base58.ml` | https://docs.tezos.com/architecture/accounts | fetched 2026-12-21 | own regex, written from the format's documentation |
| Zcash (ZEC) Transparent Address, Zcash (ZEC) Sapling Address | Zcash protocol specification, sections 5.6.1.1 and 5.6.3.1 | https://zips.z.cash/protocol/protocol.pdf | fetched 2026-12-21 | own regex, written from the format's documentation |
| Dash (DASH) Wallet Address | Dash Core `src/chainparams.cpp` (`PUBKEY_ADDRESS` 76) | https://github.com/dashpay/dash/blob/master/src/chainparams.cpp | fetched 2026-12-21 | own regex, written from the format's documentation |
| Filecoin (FIL) Address | Filecoin specification, Address | https://spec.filecoin.io/appendix/address/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Avalanche (AVAX) Wallet Address | Avalanche documentation, Cryptographic Primitives | https://build.avax.network/docs/rpcs/other/standards/cryptographic-primitives | fetched 2026-12-21 | own regex, written from the format's documentation |
| Kaspa (KAS) Wallet Address | rusty-kaspa `crypto/addresses` (prefix, versions, checksum) | https://github.com/kaspanet/rusty-kaspa/tree/master/crypto/addresses | fetched 2026-12-21 | own regex, written from the format's documentation |
| IPFS Content Identifier (CIDv0), IPFS Content Identifier (CIDv1) | IPFS documentation, Content Identifiers | https://docs.ipfs.tech/concepts/content-addressing/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Ethereum Name Service (ENS) Name | ENS documentation, ETH Registrar (names of 3 characters or more) | https://docs.ens.domains/registry/eth/ | fetched 2026-12-21 | own regex, written from the format's documentation |

## cloud

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|
| Adafruit IO API Key, Airtable OAuth Token, Anypoint Platform Client ID, Apideck API Key, Apify API Key, Atlassian Data Center Personal Access Token, Auth0 Management API Token, Auth0 OAuth Client Secret, Azure App Configuration Connection String, Azure Batch Account Key, Azure Container Registry Token, Azure Cosmos DB Key, Bannerbear API Key, Baseten API Key, Bitbucket App Password, Braintrust API Key, Buildkite Agent Token, Caflou API Key, CircleCI Personal Access Token, Close CRM API Key, Cloudflare API Token, Cloudflare Global API Key, Composio API Key, Contentful Personal Access Token, Deno Deploy Token, Dfuse API Key, Docker Hub Access Token, Documo API Key, Dotdigital API User, ElevenLabs API Key, Endor Labs API Key, Enterprise Secrets Key, Figma Personal Access Token, Finage API Key, Fireworks AI API Key, Fleetbase API Key, Flexport API Token, FlightLabs API Key, FullStory API Key, Gemini API Key, GitBook API Token, GoCardless API Key, Google Cloud Application Default Credentials, Google Cloud Service Account JSON, GraphCMS API Token, Groq API Key, HubSpot Private App Access Token, Humio API Token, Infisical Service Token, JFrog Artifactory Reference Token, Klaviyo API Key, Kong Konnect Token, Lambda Cloud API Key, LangSmith API Key, LaunchDarkly API Key, Lob API Key, LocationIQ API Key, Loops API Key, Mapbox Secret Access Token, NVIDIA API Key, NVIDIA NGC API Key, New Relic Insights Insert Key, New Relic Insights Query Key, New Relic License Key, New Relic Mobile App Token, Nightfall API Key, Okta API Token, OneLogin Client Secret, OpenRouter API Key, Pagar.me API Key, PayPal OAuth Token, Paystack Secret Key, Pganalyze Read Key, Pinecone API Key, PostHog API Key, Prontuno API Key, Prontuno SMTP Password, PubNub Publish Key, PubNub Subscription Key, Ramp API Key, Razorpay API Key, Really Simple Systems API Key, Recharge API Key, Replicate API Token, Resend API Key, Robinhood Crypto API Key, Rootly API Key, SaladCloud API Key, Salesforce Access Token, Salesforce OAuth Client Secret, Salesforce Refresh Token, Serval API Key, Signable API Key, SonarCloud Token, Sourcegraph Cody API Key, SparkPost API Key, SpectralOps API Token, Supabase Personal Access Token, Tableau Personal Access Token, Tailscale API Key, Trello API Key, Ubidots API Token, Unkey Root Key, Voiceflow API Key, WePay API Key, Webex Bot Token, Weights & Biases API Key, Zendesk Domain, Zoho CRM API Token, xAI API Key | secrets detector database | | bb97c3e | AGPL-3.0 |
| GitHub Fine-Grained Personal Access Token, GitLab Personal Access Token, GitLab Pipeline Trigger Token, GitLab Runner Authentication Token, OpenAI API Key, Anthropic API Key, Anthropic Admin API Key, Hugging Face Access Token, DigitalOcean Personal Access Token, DigitalOcean OAuth Access Token, Postman API Key, Doppler Personal Token, Linear API Key, Grafana Service Account Token, Atlassian API Token, Sentry User Auth Token, Databricks API Token, Pulumi Access Token, HashiCorp Vault Service Token, Terraform Cloud API Token, Telegram Bot Token (the token formats; Telegram Bot Token without gitleaks' keyword context) | gitleaks | https://github.com/gitleaks/gitleaks/blob/v8.30.1/config/gitleaks.toml | v8.30.1 | MIT |
| 1Password Secret Key, 1Password Service Account Token, Adobe Client Secret, Age Secret Key, Airtable Personal Access Token, Alibaba Cloud AccessKey ID, JFrog Artifactory API Key, Clojars Deploy Token, Cloudflare Origin CA Key, Duffel Access Token, EasyPost API Key, Flutterwave Secret Key, Flutterwave Public Key, Fly.io Access Token, Frame.io Developer Token, GitLab Deploy Token, GitLab Feed Token, GitLab Incoming Email Token, GitLab SCIM Token, GitLab Feature Flags Client Token, GitLab Agent For Kubernetes Token, GitLab OAuth Application Secret, GitLab CI/CD Job Token, GitLab Session Cookie, Grafana Cloud API Token, Grafana API Key, Harness Access Token, Hugging Face Organization API Token, Infracost API Key, 42 Intra Client Secret, MaxMind License Key, New Relic Browser API Key, Octopus Deploy API Key, OpenShift User Token, Perplexity API Key, PlanetScale Service Token, PlanetScale OAuth Token, PlanetScale Database Password, Prefect API Key, ReadMe API Key, RubyGems API Key, Scalingo API Token, Brevo API Key, Shippo API Token, Slack App-Level Token, Slack Configuration Access Token, Slack Configuration Refresh Token, HashiCorp Vault Batch Token, Sentry Organization Auth Token, Sourcegraph Access Token, SonarQube Token, Plaid Access Token, Defined Networking API Key, Typeform Personal Access Token, Azure Entra ID Client Secret; the routable token forms of GitLab Personal Access Token and GitLab Runner Authentication Token; the `ntn_` form of Notion Integration Token (pywhat/Data/regex.json) (the token formats, without gitleaks' keyword context) | gitleaks | https://github.com/gitleaks/gitleaks/blob/v8.30.1/config/gitleaks.toml | v8.30.1 | MIT |
| Amazon Bedrock API Key, Amazon Bedrock Short-Term API Key | AWS Security Blog, Securing Amazon Bedrock API keys (the prefixes of both key kinds) | https://aws.amazon.com/blogs/security/securing-amazon-bedrock-api-keys-best-practices-for-implementation-and-management/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Axiom API Token, Axiom Personal Access Token | axiomhq/axiom-py `src/axiom_py/util.py` (`xaat-`, `xapt-`) | https://github.com/axiomhq/axiom-py/blob/main/src/axiom_py/util.py | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Azure Storage Account Connection String | Microsoft Learn, Configure Azure Storage connection strings; 512-bit account keys | https://learn.microsoft.com/en-us/azure/storage/common/storage-configure-connection-string | fetched 2026-12-21 | own regex, written from the format's documentation |
| Bitwarden Secrets Manager Access Token | Bitwarden Help, Access tokens; bitwarden/sdk-internal `crates/bitwarden-access-token` | https://bitwarden.com/help/access-tokens/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Browserbase API Key | browserbase/stagehand `packages/cli/README.md` (`bb_live_`) | https://github.com/browserbase/stagehand/blob/main/packages/cli/README.md | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Cerebras API Key | Cerebras/vscode-cerebras-chat `src/provider.ts` (prefix and length check) | https://github.com/Cerebras/vscode-cerebras-chat/blob/main/src/provider.ts | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Doppler Audit Token, Doppler CLI Token, Doppler Personal Token, Doppler SCIM Token, Doppler Service Account Token, Doppler Service Token | Doppler documentation, Token formats | https://docs.doppler.com/reference/auth-token-formats | fetched 2026-12-21 | own regex, written from the format's documentation |
| E2B API Key | e2b-dev/infra `packages/shared/pkg/keys` (`e2b_` and 20 random bytes in hex) | https://github.com/e2b-dev/infra/blob/main/packages/shared/pkg/keys/key.go | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Firecrawl API Key | firecrawl/firecrawl `apps/api/src/lib/parseApi.ts` (`fc-` and a UUID without dashes) | https://github.com/firecrawl/firecrawl/blob/main/apps/api/src/lib/parseApi.ts | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Honeycomb Ingest Key | honeycombio/libhoney-go `libhoney.go` (64 character ingest keys) | https://github.com/honeycombio/libhoney-go/blob/main/libhoney.go | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Kubernetes Bootstrap Token | Kubernetes documentation, Authenticating with Bootstrap Tokens (the regex is given there) | https://kubernetes.io/docs/reference/access-authn-authz/bootstrap-tokens/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Langfuse Public Key, Langfuse Secret Key | langfuse/langfuse `packages/shared/src/server/auth/apiKeys.ts` (prefix and a UUID) | https://github.com/langfuse/langfuse/blob/main/packages/shared/src/server/auth/apiKeys.ts | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Neon API Key | Neon documentation, Manage API keys (`napi_` and 64 characters) | https://neon.com/docs/manage/api-keys | fetched 2026-12-21 | own regex, written from the format's documentation |
| Netlify Personal Access Token | Netlify's announcement, Change to the Netlify authentication token format (`nfp`); netlify/cli tests (`nfp_`) | https://answers.netlify.com/t/change-to-the-netlify-authentication-token-format/106146 | fetched 2026-12-21 | own regex, written from the format's documentation |
| Polar Organization Access Token | Polar documentation, Organization Access Tokens; polarsource/polar `server/polar/kit/crypto.py` (length and CRC-32 checksum) | https://docs.polar.sh/integrate/oat | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Render API Key | render-oss/sdk README (`rnd_`) | https://github.com/render-oss/sdk | fetched 2026-12-21 | own regex, written from the vendor's source code |
| Stripe Webhook Signing Secret | Stripe documentation, Webhooks (`whsec_`) | https://docs.stripe.com/webhooks | fetched 2026-12-21 | own regex, written from the format's documentation |
| Supabase Publishable Key, Supabase Secret Key | Supabase documentation, API keys (prefixes); supabase/supabase `docker/utils/add-new-auth-keys.sh` (shape) | https://supabase.com/docs/guides/getting-started/api-keys | fetched 2026-12-21 | own regex, written from the format's documentation |
| Tavily API Key | Tavily documentation, Search endpoint (`tvly-`) | https://docs.tavily.com/documentation/api-reference/endpoint/search | fetched 2026-12-21 | own regex, written from the format's documentation |
| Together AI API Key | Together AI documentation, API keys (`tgo_v1_`, `tgp_v1_`) | https://docs.together.ai/docs/administration/api-keys | fetched 2026-12-21 | own regex, written from the format's documentation |
| Vercel Personal Access Token | Vercel changelog, New token formats and secret scanning (`vcp`); vercel/sdk (`vcp_`) | https://vercel.com/changelog/new-token-formats-and-secret-scanning | fetched 2026-12-21 | own regex, written from the format's documentation |

## ctf

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|

## network

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|
| Aha Domain, Azure API Management Direct Management Key, Azure API Management Subscription Key, Azure Function URL, Azure OpenAI Endpoint, ClickHelp URL, Couchbase Capella URL, Datadog Site, Deputy Domain, Duo Security Domain, FTP URL With Credentials, Fibery Domain, Freshdesk Domain, HashiCorp Cloud (HCP) Vault URL, Hasura Domain, InvoiceOcean Domain, Kanban Tool Domain, LDAP URL, LiveAgent Domain, Loggly Domain, Mite Domain, OpenVPN API URL, SQL Server Connection String, Sauce Labs Domain, SignalWire Domain, Sumo Logic API Endpoint, Tines Webhook URL, URL With Credentials, User.com Domain, ZulipChat Domain | secrets detector database | | bb97c3e | AGPL-3.0 |

## ids

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|
| Australian Business Number (ABN) | Australian Business Register, Format of the ABN | https://abr.business.gov.au/Help/AbnFormat | fetched 2026-12-21 | own regex, written from the format's documentation |
| Brazilian CNPJ Number | Receita Federal, Manual de Cálculo do DV do CNPJ (alphanumeric CNPJ) | https://www.gov.br/receitafederal/pt-br/centrais-de-conteudo/publicacoes/documentos-tecnicos/cnpj | fetched 2026-12-21 | own regex, written from the format's documentation |
| Chinese Resident Identity Card Number | GB 11643-1999, Citizen identification number (copy published by the Beijing government; the standard's record on openstd.samr.gov.cn) | https://zjw.beijing.gov.cn/Portals/0/zhuanti/fazhan/身份证GB11643-1999.pdf | fetched 2026-12-21 | own regex, written from the format's documentation |
| French Social Security Number (NIR) | INSEE, Identifiant d'individus : NIR | https://xml.insee.fr/schema/nir.html | fetched 2026-12-21 | own regex, written from the format's documentation |
| IMDb Name ID, IMDb Title ID | IMDb Developer, Key Concepts (IMDb IDs) | https://developer.imdb.com/documentation/key-concepts | fetched 2026-12-21 | own regex, written from the format's documentation |
| Indian Aadhaar Number | UIDAI, Approach for Aadhaar Seeding v1.1 (June 2015): 12 digits, not starting with 0 or 1, Verhoeff check | https://ia801601.us.archive.org/13/items/aadhaar_seeding_june_2015_v1.1/aadhaar_seeding_june_2015_v1.1.pdf | fetched 2026-12-21 | own regex, written from the format's documentation |
| Indian Permanent Account Number (PAN) | Income Tax Department, How PAN is formed | https://www.incometaxindia.gov.in/w/how-pan-is-formed-and-how-it-gets-its-unique-identity- | fetched 2026-12-21 | own regex, written from the format's documentation |
| International Mobile Equipment Identity (IMEI) | 3GPP TS 23.003, clause 6.2.1 and annex B | https://www.3gpp.org/ftp/Specs/archive/23_series/23.003/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| International Securities Identification Number (ISIN) | ISO/TC 68, What is ISIN? | https://committee.iso.org/sites/tc68/home/articles/content-left-area/articles/what-is-isin.html | fetched 2026-12-21 | own regex, written from the format's documentation |
| International Standard Book Number (ISBN-10) | ISBN Users' Manual, 4. Structure of ISBN (International ISBN Agency, archived) | https://web.archive.org/web/20130522043458/www.isbn.org/standards/home/isbn/international/html/usm4.htm | fetched 2026-12-21 | own regex, written from the format's documentation |
| International Standard Music Number (ISMN) | Library of Congress (U.S. ISMN Agency), Numerical Structure of ISMN | https://www.loc.gov/ismn/structure.html | fetched 2026-12-21 | own regex, written from the format's documentation |
| International Standard Serial Number (ISSN) | ISSN International Centre, What is an ISSN?; Library of Congress, Calculating the Check Digit | https://www.issn.org/understanding-the-issn/what-is-an-issn/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| Legal Entity Identifier (LEI) | ISO 17442-1:2019, clauses 4 and 5 (ISO's preview) | https://cdn.standards.iteh.ai/samples/75998/2b77042cb3a346fda3b26dfd6bfd42ca/ISO-17442-2019.pdf | fetched 2026-12-21 | own regex, written from the format's documentation |
| Spanish Foreigner Identity Number (NIE), Spanish National Identity Document (DNI) Number | Ministerio del Interior, Cálculo del dígito de control del NIF/NIE | https://www.interior.gob.es/opencms/es/servicios-al-ciudadano/tramites-y-gestiones/dni/calculo-del-digito-de-control-del-nif-nie/ | fetched 2026-12-21 | own regex, written from the format's documentation |
| UPU S10 Postal Item Identifier | UPU standard S10-12, 5.4 Check digit | https://www.upu.int/UPU/media/upu/files/postalSolutions/programmesAndServices/standards/S10-12.pdf | fetched 2026-12-21 | own regex, written from the format's documentation |
| United States Postal Service (USPS) Tracking Number | USPS Publication 199, version 35 (IMpb, MOD 10 check digit) | https://postalpro.usps.com/pub199 | fetched 2026-12-21 | own regex, written from the format's documentation |
| Vehicle Identification Number (VIN) | 49 CFR 565.13 and 565.15 | https://www.ecfr.gov/current/title-49/subtitle-B/chapter-V/part-565 | fetched 2026-12-21 | own regex, written from the format's documentation |

## files

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|

## social

| Regexes | Project | URL | Version | Licence |
|---|---|---|---|---|
