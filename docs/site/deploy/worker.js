// The docs' own address. docs.coldwave.sh is this same site with the docs' home at its
// root: "/" there answers with the page built at /docs/, and /docs/ there leads to "/", so
// the address says docs once. Only these addresses reach this script (wrangler.jsonc,
// `run_worker_first`); every other one is answered from the built files without it.
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.hostname === "docs.coldwave.sh") {
      if (url.pathname !== "/") return Response.redirect(`${url.origin}/${url.search}`, 301);
      return env.ASSETS.fetch(new Request(`${url.origin}/docs/`, request));
    }
    return env.ASSETS.fetch(request);
  },
};
