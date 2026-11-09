// Official Embedded Signup for an existing WhatsApp Business app (coexistence).
await (async () => {
  let done = false;
  let listener;
  let timer;
  let returnTimer;
  let cancelListener;
  let policyListener;
  let code;
  let finish;
  let missingAuthorization = false;
  const observed = { sdk_callback: false, signup_event: false, facebook_message: false,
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
    if (code && !finish) return 'signup_result_missing';
    if (finish || missingAuthorization) return 'authorization_missing';
    return 'timeout';
  };
  const awaitCounterpart = () => {
    // The user has returned from the dialog. Leave time for the other callback,
    // but do not keep the button blocked for the full interactive signup deadline.
    if (!returnTimer && !done) returnTimer = setTimeout(() => end(missingResult()), 15000);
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
      await new Promise((resolve, reject) => {
        const old = document.getElementById('numamatsu-meta-sdk');
        if (old) old.remove();
        const script = document.createElement('script');
        script.id = 'numamatsu-meta-sdk';
        script.src = 'https://connect.facebook.net/pt_BR/sdk.js';
        script.async = true;
        const timeout = setTimeout(() => reject(new Error('sdk_load')), 15000);
        script.onload = () => { clearTimeout(timeout); resolve(); };
        script.onerror = () => { clearTimeout(timeout); reject(new Error('sdk_load')); };
        document.head.appendChild(script);
      });
    }
    const sdk = window.FB;
    sdk.init({ appId: config.app_id, version: config.version, xfbml: false, autoLogAppEvents: false });
    timer = setTimeout(() => end(missingResult()), 300000);
    cancelListener = () => end('cancelled');
    window.addEventListener('numamatsu-meta-cancel', cancelListener);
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
    sdk.login(response => {
      if (done) return;
      observed.sdk_callback = true;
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
    }, {
      config_id: config.config_id,
      response_type: 'code',
      override_default_response_type: true,
      extras: {
        setup: {},
        featureType: 'whatsapp_business_app_onboarding',
        sessionInfoVersion: '3',
      },
    });
  } catch (error) {
    end(error?.message === 'sdk_load' ? 'sdk_load' : failure(error));
  }
  await completion;
})();
