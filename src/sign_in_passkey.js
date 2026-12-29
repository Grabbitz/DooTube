(function(googleDomains, exactHosts) {
  const host = location.hostname;
  const regionalAccount = googleDomains.some(domain => host === `accounts.${domain}`);
  const regionalCookieEndpoint = location.pathname.startsWith("/accounts/") &&
    googleDomains.some(domain => host === domain || host === `www.${domain}`);
  if (!exactHosts.includes(host) && !regionalAccount && !regionalCookieEndpoint) return;
  try {
    delete window.PublicKeyCredential;
    Object.defineProperty(window, "PublicKeyCredential", { value: undefined, configurable: false });
  } catch (error) {}
  try {
    const credentials = navigator.credentials;
    if (!credentials) return;
    const prototype = Object.getPrototypeOf(credentials);
    const wrap = (original) => typeof original !== "function" ? original : function (options) {
      if (options && options.publicKey) {
        return Promise.reject(new DOMException("Passkeys aren't available in DooTube.", "NotAllowedError"));
      }
      return original.apply(this, arguments);
    };
    prototype.get = wrap(prototype.get);
    prototype.create = wrap(prototype.create);
  } catch (error) {}
})
