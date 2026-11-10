// Official Embedded Signup for an existing WhatsApp Business app (coexistence).
await (async () => {
  let done = false;
  let listener;
  let timer;
  let returnTimer;
  let cancelListener;
  let policyListener;
  let launchButton;
  let launchListener;
  let loadTimer;
  let code;
  let finish;
  let missingAuthorization = false;
  const observed = { ready_to_launch: false, login_started: false, sdk_callback: false,
    auth_response: false, access_token: false, sdk_status: 'not_received', user_activation: null,
    signup_event: false, facebook_message: false,
    other_facebook_origin: false, browser_blocked: false };
  const diagnostic = () => ({ ...observed, authorization: !!code, completion: !!finish });
  let lastDiagnostic;
  const report = () => {
    if (done) return;
    const snapshot = diagnostic();
    const serialized = JSON.stringify(snapshot);
    if (serialized === lastDiagnostic) return;
    lastDiagnostic = serialized;
    dioxus.send({ progress: true, diagnostic: snapshot, code: '', phone_id: '', waba_id: '', error: '' });
  };
  // Keep Dioxus eval alive until a terminal callback; otherwise its wrapper closes the channel.
  let release;
  const completion = new Promise(resolve => { release = resolve; });
  const clean = () => {
    if (timer) clearTimeout(timer);
    if (returnTimer) clearTimeout(returnTimer);
    if (loadTimer) clearTimeout(loadTimer);
    if (launchButton && launchListener) launchButton.removeEventListener('click', launchListener);
    if (launchButton) launchButton.disabled = true;
    if (cancelListener) window.removeEventListener('numamatsu-meta-cancel', cancelListener);
    if (listener) window.removeEventListener('message', listener);
    if (policyListener) window.removeEventListener('securitypolicyviolation', policyListener);
  };
  const end = (error, result = {}) => {
    if (done) return;
    done = true;
    clean();
    try { dioxus.send({ progress: false, diagnostic: diagnostic(), code: '', phone_id: '', waba_id: '', error, ...result }); }
    finally { release(); }
  };
  const missingResult = () => {
    if (observed.browser_blocked) return 'browser_blocked';
    if (observed.access_token && !code) return 'unexpected_token_response';
    if (code && !finish) return 'signup_result_missing';
    if (finish || missingAuthorization) return 'authorization_missing';
    return 'timeout';
  };
  const settle = () => {
    if (code && !finish) {
      // The backend must independently verify this code, discover exactly one
      // authorized WABA and verify an existing Business-app phone. Empty IDs
      // never mean that the browser can choose or authorize an account.
      end('', { code, phone_id: '', waba_id: '' });
    } else end(missingResult());
  };
  const awaitCounterpart = () => {
    // The user has returned from the dialog. Leave time for the other callback,
    // but do not keep the button blocked for the full interactive signup deadline.
    if (!returnTimer && !done) returnTimer = setTimeout(settle, 15000);
  };
  const failure = error => {
    const text = String(error?.error_message || error?.message || error || '');
    if (/jssdk|javascript.*sdk/i.test(text)) return 'jssdk_disabled';
    if (/domain|domínio|dominio|URL.*(allow|permit|inclu)/i.test(text)) return 'domain_not_allowed';
    return 'meta_configuration';
  };
  const numeric = id => typeof id === 'string' && /^[0-9]{1,32}$/.test(id);
  const send = () => {
    if (!code || !finish) return;
    end('', { code, phone_id: finish.phone_number_id || '', waba_id: finish.waba_id });
  };
  try {
    const config = await dioxus.recv();
    cancelListener = () => end('cancelled');
    window.addEventListener('numamatsu-meta-cancel', cancelListener);
    policyListener = event => {
      if (event.disposition !== 'enforce') return;
      let origin;
      try { origin = new URL(event.blockedURI).origin; } catch { return; }
      if (!['https://connect.facebook.net', 'https://staticxx.facebook.com',
        'https://www.facebook.com', 'https://web.facebook.com', 'https://m.facebook.com'].includes(origin)) return;
      observed.browser_blocked = true;
      report();
    };
    window.addEventListener('securitypolicyviolation', policyListener);
    report();
    if (!window.FB) {
      await Promise.race([new Promise((resolve, reject) => {
        const old = document.getElementById('numamatsu-meta-sdk');
        if (old) old.remove();
        const script = document.createElement('script');
        script.id = 'numamatsu-meta-sdk';
        script.src = 'https://connect.facebook.net/pt_BR/sdk.js';
        script.async = true;
        loadTimer = setTimeout(() => reject(new Error('sdk_load')), 15000);
        script.onload = () => { clearTimeout(loadTimer); resolve(); };
        script.onerror = () => { clearTimeout(loadTimer); reject(new Error('sdk_load')); };
        document.head.appendChild(script);
      }), completion]);
    }
    if (done) return;
    const sdk = window.FB;
    sdk.init({ appId: config.app_id, version: config.version, xfbml: false, autoLogAppEvents: false });
    listener = event => {
      if (done) return;
      // Observe alternate official origins without trusting their signup payloads.
      if (['https://facebook.com', 'https://m.facebook.com', 'https://business.facebook.com'].includes(event.origin)) {
        observed.other_facebook_origin = true;
        report();
      }
      if (!['https://www.facebook.com', 'https://web.facebook.com'].includes(event.origin)) return;
      observed.facebook_message = true;
      report();
      if (!observed.login_started) return;
      let data;
      try { data = typeof event.data === 'string' ? JSON.parse(event.data) : event.data; } catch { return; }
      if (data?.type !== 'WA_EMBEDDED_SIGNUP') return;
      observed.signup_event = true;
      report();
      if (['FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING', 'FINISH'].includes(data.event)) {
        if (finish) return;
        const phone = data.data?.phone_number_id;
        const missingPhone = (phone === undefined || phone === '') && data.event === 'FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING';
        if ((!missingPhone && !numeric(phone)) || !numeric(data.data?.waba_id)) {
          end('invalid_result');
          return;
        }
        // A FINISH event alone is never proof of coexistence. The backend independently
        // verifies the app-linked phone using the authenticated Graph API before saving.
        finish = data.data;
        report();
        send();
        awaitCounterpart();
      } else if (typeof data.event === 'string' && data.event.startsWith('FINISH')) end('unsupported_flow');
      else if (data.event === 'CANCEL') end('cancelled');
      else if (data.event === 'ERROR') end(failure(data.data));
    };
    window.addEventListener('message', listener);
    const authorizationCallback = response => {
      if (done) return;
      observed.sdk_callback = true;
      observed.auth_response = !!response?.authResponse;
      observed.access_token = typeof response?.authResponse?.accessToken === 'string' && !!response.authResponse.accessToken;
      observed.sdk_status = ['connected', 'not_authorized', 'unknown'].includes(response?.status) ? response.status : 'other';
      if (response?.error) { end(failure(response.error)); return; }
      const authorization = response?.authResponse?.code;
      if (typeof authorization !== 'string' || !authorization) {
        // An empty SDK callback is not a CANCEL event. In mobile browsers it may
        // precede the signup completion message or a later authorization callback.
        // This does not mean the user has returned: the dialog may still be open.
        // Keep the interactive deadline; only code/FINISH starts the shorter wait.
        // Never authorize from the FINISH event alone.
        missingAuthorization = true;
        report();
        return;
      }
      if (authorization.length > 8192) { end('invalid_result'); return; }
      code = authorization;
      report();
      send();
      awaitCounterpart();
    };
    const loginOptions = {
      config_id: config.config_id,
      response_type: 'code',
      override_default_response_type: true,
      extras: {
        setup: {},
        featureType: 'whatsapp_business_app_onboarding',
        sessionInfoVersion: '3',
      },
    };
    // This handler is attached to the DOM button, not scheduled through an async
    // Rust callback. FB.login must run directly inside the user's next click.
    launchButton = document.getElementById('numamatsu-meta-launch');
    if (!launchButton) { end('launch_unavailable'); return; }
    launchListener = event => {
      if (done || observed.login_started || event.isTrusted === false) return;
      const active = window.navigator?.userActivation?.isActive;
      observed.user_activation = typeof active === 'boolean' ? active : null;
      if (active === false) { end('user_activation_required'); return; }
      observed.ready_to_launch = false;
      observed.login_started = true;
      launchButton.disabled = true;
      clearTimeout(timer);
      timer = setTimeout(settle, 300000);
      report();
      try { sdk.login(authorizationCallback, loginOptions); }
      catch (error) { end(failure(error)); }
    };
    launchButton.addEventListener('click', launchListener);
    // Do not leave a prepared nonce and button active indefinitely.
    timer = setTimeout(() => end('timeout'), 120000);
    observed.ready_to_launch = true;
    report();
  } catch (error) {
    end(error?.message === 'sdk_load' ? 'sdk_load' : failure(error));
  }
  await completion;
})();
