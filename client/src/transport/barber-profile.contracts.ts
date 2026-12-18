export interface BarberSpecialty {
  specialty_key: string
  display_name: Record<string, string>
}

export interface BarberProfile {
  barber_id: string
  display_name: string
  specialties: string[]
  is_listed: boolean
}

export interface CreateBarberProfileRequest {
  display_name: string
  specialties: string[]
}
