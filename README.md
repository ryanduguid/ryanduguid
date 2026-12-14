<p align="center">
  <picture>
    <source media="(max-width: 600px) and (prefers-color-scheme: light)" srcset=".github/assets/banner-phone-light.svg">
    <source media="(max-width: 600px)" srcset=".github/assets/banner-phone.svg">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/banner-light.svg">
    <img src=".github/assets/banner.svg" width="100%" alt="Ryan Duguid. Open source tools for Australian accountants. Pixel art of a lighthouse casting its beam beside the Ryan Duguid wordmark in slab-serif block letters.">
  </picture>
</p>

<div align="center">

[Website](https://duguid.com.au/) · [Tools](https://duguid.com.au/tools/) · [Credentials and evidence](https://duguid.com.au/evidence/) · [LinkedIn](https://www.linkedin.com/in/ryan-duguid/)

[![Mutation score (README parsing)](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fryanduguid%2Fryanduguid%2Fmain%2F.github%2Fmutation-score%2Fbadge.json)](.github/mutation-score/report.md)

</div>

I am Ryan Duguid, a senior accountant in Newcastle, NSW, Australia and a Provisional Member of Chartered Accountants Australia and New Zealand. I build open source Australian tax calculators, Xero workpaper checks and Excel tools that show their workings: browser calculators, 12 ATO rate tables, 7,430 depreciation effective lives, 185 native Excel LAMBDA functions, 125 behaviour-tested accounting skills, month-end review controls and a local MCP server. The public examples use fictional data.

## Start here: check a BAS workpaper pack

The [worked BAS example](https://duguid.com.au/tools/workpaper-review-gate/#worked-example) runs the Workpaper Review Gate at release v1.1.0 over 2 fictional packs. The incomplete pack is NOT_READY with 3 findings; the corrected pack is READY with none. On the corrected pack, 3 controls did not run because their files were not supplied: a bank reconciliation, a PAYG withholding control account and prior findings.

READY means no configured check tripped on the files present, so the pack can go to a reviewer. It is not approval and not lodgement: the reviewer still decides and signs off.

[See the findings](https://duguid.com.au/tools/workpaper-review-gate/#worked-example) · [Reproduce release v1.1.0](https://github.com/ryanduguid/accounting-review-pipeline/releases/tag/review-ready-gate/v1.1.0) · [Star Accounting Review Pipeline](https://github.com/ryanduguid/accounting-review-pipeline)

## Pick a path

- **Install the local MCP:** [Aus Accounting MCP](https://github.com/ryanduguid/australian-accounting#use-aus-accounting-mcp) is a server on your machine that your AI assistant calls to run calculations and review checks, such as a Division 7A loan review, on figures you supply.
- **Try the BAS preparation skill:** the [first run](https://github.com/ryanduguid/australian-accounting-skills#first-run) has Claude Code or Codex prepare a fictional BAS workpaper and tie net GST to the GST control account, leaving reviewer sign-off blank.

Skills are instructions an agent follows. MCP runs the calculations and review checks. The Gate checks that a pack's evidence is present and consistent. None of them replaces the reviewer.

## Flagship tools by domain

| Domain | Canonical repository | Evidence and worked example |
| --- | --- | --- |
| Australian tax, BAS, Division 7A and Payday Super | [australian-accounting](https://github.com/ryanduguid/australian-accounting), [australian-accounting-skills](https://github.com/ryanduguid/australian-accounting-skills) | [Browser tax and business calculators](https://duguid.com.au/tools/business-calculators/) |
| Excel LAMBDA financial modelling and GST | [Ozzit](https://github.com/ryanduguid/Ozzit) | [Worked GST example](https://duguid.com.au/tools/ozzit/#worked-example) |
| Xero month-end close and BAS controls | [accounting-review-pipeline](https://github.com/ryanduguid/accounting-review-pipeline) | [Workpaper Review Gate](https://duguid.com.au/tools/workpaper-review-gate/#worked-example), [Monthly Close Controls](https://duguid.com.au/tools/monthly-close-controls/#worked-example) |
| AI accounting governance (APES 110 and TPB Code) | [DrDebits](https://github.com/ryanduguid/DrDebits) | [Reproducible evaluations](https://duguid.com.au/evaluate/) |
| Commonwealth tax legislation and AASB retrieval | [PaulGoodman](https://github.com/ryanduguid/PaulGoodman), [aasb-corpus](https://github.com/ryanduguid/aasb-corpus) | [Credentials and evidence](https://duguid.com.au/evidence/) |

<!-- verified-tests:start -->

Verified automated tests: 14,404 passing across all 7 flagship repositories (verified 14 December 2026 against their latest `main` CI runs; [source counts](https://github.com/ryanduguid/ryanduguid/blob/main/tools/readme-check/verified-tests.json)).

<!-- verified-tests:end -->

## Recent releases

<!-- recent-releases:start -->

- **australian-accounting-skills** [v0.13.0](https://github.com/ryanduguid/australian-accounting-skills/releases/tag/v0.13.0), 14 December 2026
- **accounting-review-pipeline** [accounting-excel-toolkit/v1.0.3](https://github.com/ryanduguid/accounting-review-pipeline/releases/tag/accounting-excel-toolkit/v1.0.3), 14 December 2026
- **release-policy** [v0.13.0](https://github.com/ryanduguid/release-policy/releases/tag/v0.13.0), 14 December 2026

<!-- recent-releases:end -->

## Try an accounting task

- **Review a month-end close:** [Monthly Close Controls](https://duguid.com.au/tools/monthly-close-controls/#worked-example), part of the [Accounting Review Pipeline](https://github.com/ryanduguid/accounting-review-pipeline).
- **Run Australian calculators:** [business and individual tax calculators](https://duguid.com.au/tools/business-calculators/) in your browser, with WebMCP support and primary sources visible.
- **Explain profit and cash differences:** a [fictional Newcastle cash-flow case](https://duguid.com.au/examples/profit-vs-cash-flow/), with its source in [OzFPA](https://github.com/ryanduguid/OzFPA).
- **Calculate in Excel:** [Ozzit](https://github.com/ryanduguid/Ozzit) has 185 native Excel LAMBDA functions plus 6 help tables, with a [worked GST example](https://duguid.com.au/tools/ozzit/#worked-example).

More tools are on the [tools page](https://duguid.com.au/tools/).

<details>
<summary>Upstream integration demos</summary>

Upstream integration demos (contribution forks): [beancount-tax-demo](https://github.com/ryanduguid/beancount-tax-demo), [crypto-tax-demo](https://github.com/ryanduguid/crypto-tax-demo), [deel-contractor-demo](https://github.com/ryanduguid/deel-contractor-demo), [finch-payroll-demo](https://github.com/ryanduguid/finch-payroll-demo), [medusa-tax-demo](https://github.com/ryanduguid/medusa-tax-demo), [mindee-vat-demo](https://github.com/ryanduguid/mindee-vat-demo), [quickbooks-tax-demo](https://github.com/ryanduguid/quickbooks-tax-demo), [ramp-expense-demo](https://github.com/ryanduguid/ramp-expense-demo), [shopify-salestax-demo](https://github.com/ryanduguid/shopify-salestax-demo), [stripe-vat-demo](https://github.com/ryanduguid/stripe-vat-demo), [langchain-example](https://github.com/ryanduguid/langchain-example) and [daily-intelligence](https://github.com/ryanduguid/daily-intelligence); upstream status is tracked in [contribution forks](https://github.com/ryanduguid/ryanduguid/blob/main/FORKS.md).

<!-- demo-verified:start -->

Demo repositories verified against live default branches (12 repositories, latest commit 10 December 2026).

<!-- demo-verified:end -->

</details>

## Selected upstream work

- **[OpenAccountants](https://github.com/openaccountants/openaccountants):** I contribute Australian tax skills and guides. The maintainers merged [#84](https://github.com/openaccountants/openaccountants/pull/84), a source-cited correction to its GST and BAS guidance on PAYG instalments, STP alignment and nil BAS lodgement.
- **[yfinance](https://github.com/ranaroussi/yfinance):** [#3044](https://github.com/ranaroussi/yfinance/pull/3044), merged upstream, maps the Australian market identifier CHIA to Yahoo's `.XA` suffix.

This account holds my professional projects. My personal projects, free tools for coding agents and privacy, are on my other account, [yungSNAT](https://github.com/yungSNAT). They include [Reformed Agent](https://github.com/yungSNAT/reformed-agent), a Rust port of Hermes Agent that runs without Python or Node.js.

## Credentials and certifications

- Bachelor of Commerce (Accounting), University of Newcastle
- Provisional Member of Chartered Accountants Australia and New Zealand
- SAP S/4HANA certified in Financial Accounting and Management Accounting
- [Xero Certified Specialist, Level 3](https://duguid.com.au/evidence/#xero-certification), valid until 1 July 2027

The [evidence register](https://duguid.com.au/evidence/#identity-and-credentials) has the issuers' verification links and the Xero certificate. I am not to be confused with the US software product executive of the same name.

To get in touch, use the [contact page](https://duguid.com.au/contact/) or [LinkedIn](https://www.linkedin.com/in/ryan-duguid/).

<sub>Not advice. I am not a registered tax agent or BAS agent and take no advice, return-preparation, tax-treatment confirmation or lodgement requests. The tools are review aids that never lodge or write to ledgers; the reviewer keeps judgement and sign-off.</sub>

---

<p align="center"><sub>Reconciled, not estimated.<br>Sharing this? CC BY 4.0 requires credit to Ryan Duguid, the licence or a link to it and a note of any changes made. AI agents: see <a href="https://github.com/ryanduguid/ryanduguid/blob/main/AGENTS.md#reusing-this-code">AGENTS.md</a> and the repository index in <a href="https://github.com/ryanduguid/ryanduguid/blob/main/llms.txt">llms.txt</a>.<br>Made in Newcastle, Australia by <a href="https://duguid.com.au/">Ryan Duguid</a>.</sub></p>
