// The namespace of each file is decided HERE (file name = namespace).
import type en from '../en'
import auth from './auth.json'
import client from './client.json'
import errors from './errors.json'
import onboarding from './onboarding.json'
import validation from './validation.json'

const ar: typeof en = { auth, client, errors, onboarding, validation }

export default ar
