// Typed against English: a missing key in any fr/*.json is a compile error here.
import type en from '../en'
import auth from './auth.json'
import client from './client.json'
import errors from './errors.json'
import onboarding from './onboarding.json'
import validation from './validation.json'

const fr: typeof en = { auth, client, errors, onboarding, validation }

export default fr
