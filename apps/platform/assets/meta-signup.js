// Official Embedded Signup for an existing WhatsApp Business app (coexistence).
await (async () => {
  let done = false;
  let listener;
  let timer;
  let code;
  let finish;
  let missingAuthorization = false;
  // Keep Dioxus eval alive until a terminal callback; otherwise its wrapper closes the channel.
  let release;
  const completion = new Promise(resolve => { release = resolve; });
  const clean = () => {
    if (timer) clearTimeout(timer);
    if (listener) window.removeEventListener('message', listener);
  };
  const end = (error, result = {}) => {
    if (done) return;
    done = true;
    clean();
    try { dioxus.send({ code: '', phone_id: '', waba_id: '', error, ...result }); }
    finally { release(); }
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
    timer = setTimeout(() => {
      if (finish || missingAuthorization) end('authorization_missing');
      else if (code) end('signup_result_missing');
      else end('timeout');
    }, 300000);
    listener = event => {
      if (!['https://www.facebook.com', 'https://web.facebook.com'].includes(event.origin)) return;
      let data;
      try { data = typeof event.data === 'string' ? JSON.parse(event.data) : event.data; } catch { return; }
      if (data?.type !== 'WA_EMBEDDED_SIGNUP') return;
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
        send();
      } else if (typeof data.event === 'string' && data.event.startsWith('FINISH')) end('unsupported_flow');
      else if (data.event === 'CANCEL') end('cancelled');
      else if (data.event === 'ERROR') end(failure(data.data));
    };
    window.addEventListener('message', listener);
    sdk.login(response => {
      if (response?.error) { end(failure(response.error)); return; }
      const authorization = response?.authResponse?.code;
      if (typeof authorization !== 'string' || !authorization) {
        // An empty SDK callback is not a CANCEL event. In mobile browsers it may
        // precede the signup completion message or a later authorization callback.
        // Keep the channel open; never authorize from the FINISH event alone.
        missingAuthorization = true;
        return;
      }
      if (authorization.length > 8192) { end('invalid_result'); return; }
      code = authorization;
      send();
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
