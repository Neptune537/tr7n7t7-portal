(() => {
  'use strict';
  const status = document.getElementById('status');
  const account = document.getElementById('account');
  const principal = document.getElementById('principal');
  const nodes = document.getElementById('nodes');
  const signOut = document.getElementById('sign-out');
  const clientId = document.body.dataset.clientId;
  const authOrigin = 'https://auth.tr7n7t7.com';
  let sessionToken = null;

  function reset(message) {
    sessionToken = null;
    account.hidden = true;
    signOut.hidden = true;
    principal.textContent = '';
    nodes.replaceChildren();
    status.textContent = message;
  }

  async function api(path, options = {}) {
    const headers = {'content-type': 'application/json'};
    if (sessionToken) headers.authorization = `Bearer ${sessionToken}`;
    const response = await fetch(`${authOrigin}${path}`, {...options, headers, cache: 'no-store'});
    if (!response.ok) throw new Error(`Verification service returned ${response.status}`);
    return response.json();
  }

  async function onGoogleCredential(result) {
    reset('Verifying your Google account…');
    try {
      const verified = await api('/api/auth/oidc', {
        method: 'POST', body: JSON.stringify({id_token: result.credential})
      });
      sessionToken = verified.session_token;
      if (!sessionToken) throw new Error('No account session was issued');
      const [me, registered] = await Promise.all([
        api('/api/auth/me'), api('/api/auth/nodes')
      ]);
      principal.textContent = me.principal_did;
      const list = Array.isArray(registered.nodes) ? registered.nodes : [];
      for (const node of list) {
        const item = document.createElement('li');
        item.textContent = `${node.label || node.node_id} (${node.node_id})`;
        nodes.appendChild(item);
      }
      if (!list.length) {
        const item = document.createElement('li');
        item.textContent = 'No nodes registered to this account yet.';
        nodes.appendChild(item);
      }
      account.hidden = false;
      signOut.hidden = false;
      status.textContent = 'Google account verified by Atlantis.';
    } catch (error) {
      reset(error.message || 'Verification failed.');
    }
  }

  signOut.addEventListener('click', async () => {
    if (sessionToken) {
      try { await fetch(`${authOrigin}/api/auth/logout`, {
        method: 'POST', headers: {'content-type':'application/json', authorization:`Bearer ${sessionToken}`},
        body: JSON.stringify({all_sessions:false}), cache:'no-store'
      }); } catch (_) { /* Local session is still cleared below. */ }
    }
    google.accounts.id.disableAutoSelect();
    reset('Signed out.');
  });

  if (!clientId || !window.google?.accounts?.id) {
    reset('Google sign-in is unavailable. Reload this page to retry.');
    return;
  }
  google.accounts.id.initialize({client_id: clientId, callback: onGoogleCredential, use_fedcm_for_button: true});
  google.accounts.id.renderButton(document.getElementById('google-button'), {
    theme: 'outline', size: 'large', text: 'signin_with'
  });
})();
